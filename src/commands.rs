//! Command implementations. Each mutating command holds the registry lock,
//! reconciles one or more installations and saves the registry atomically.

use std::collections::BTreeMap;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

use crate::content::Library;
use crate::fsutil::{inspect, sha256_hex, Existing};
use crate::install::{reconcile, Options, Report, Verb};
use crate::registry::{self, Installation, Lock, Registry, Selection, ToolMode};
use crate::tools::{self, Scope, Tool, ALL_TOOLS};
use crate::ui;

pub struct Ctx {
    pub lib: Library,
    pub scope: Scope,
    pub root: PathBuf,
    /// `--tool` values; `None` means automatic detection.
    pub tools: Option<Vec<Tool>>,
    pub dry_run: bool,
}

type CmdResult = Result<i32, String>;

fn tool_list(tools: &[Tool]) -> String {
    if tools.is_empty() {
        return "none".into();
    }
    tools
        .iter()
        .map(Tool::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn header(ctx: &Ctx, scope: Scope, root: &Path) {
    let dry = if ctx.dry_run {
        " [dry run: no files or registry entries will change]"
    } else {
        ""
    };
    println!("{scope} {}{dry}", root.display());
}

fn no_tools_error(scope: Scope, root: &Path) -> String {
    let markers: Vec<String> = ALL_TOOLS
        .iter()
        .flat_map(|t| t.markers(scope).iter().map(|m| m.to_string()))
        .collect();
    let mut msg = format!(
        "no supported AI tool configuration detected in {} (looked for {}).\nChoose tools explicitly, e.g. `--tool claude` (repeatable: --tool claude --tool cursor).",
        root.display(),
        markers.join(", ")
    );
    if scope == Scope::Project && root.join("AGENTS.md").exists() {
        msg.push_str("\nAGENTS.md was found, but it is read by several tools; use `--tool codex` to install Codex skills.");
    }
    msg
}

/// Merges a selection item; returns a note for the user if nothing could be merged.
fn merge_selection(
    inst: &mut Installation,
    item: &str,
    mode: ToolMode,
    tools: &[Tool],
) -> Option<String> {
    match inst.selections.iter_mut().find(|s| s.item == item) {
        None => {
            inst.selections.push(Selection {
                item: item.to_string(),
                mode,
                tools: tools.to_vec(),
            });
            None
        }
        Some(sel) if sel.mode == ToolMode::Explicit && mode == ToolMode::Auto => {
            let missing: Vec<Tool> = tools
                .iter()
                .copied()
                .filter(|t| !sel.tools.contains(t))
                .collect();
            if missing.is_empty() {
                None
            } else {
                Some(format!(
                    "{item} is restricted to {} (explicit --tool); not expanding to {}. Use --tool to add tools.",
                    tool_list(&sel.tools),
                    tool_list(&missing)
                ))
            }
        }
        Some(sel) => {
            for t in tools {
                if !sel.tools.contains(t) {
                    sel.tools.push(*t);
                }
            }
            sel.tools.sort();
            None
        }
    }
}

fn finish(reg: &mut Registry, ctx: &Ctx, report: &Report) -> CmdResult {
    report.print(ctx.dry_run);
    if !ctx.dry_run {
        reg.prune_empty();
        reg.save()?;
    }
    if let Some(e) = &report.error {
        return Err(format!(
            "{e}\nCompleted changes were recorded; re-run the command after fixing the problem."
        ));
    }
    Ok(0)
}

fn git_remote(root: &Path) -> Option<String> {
    let config = std::fs::read_to_string(root.join(".git/config")).ok()?;
    let mut in_origin = false;
    for line in config.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_origin = line == "[remote \"origin\"]";
        } else if in_origin {
            if let Some(url) = line.strip_prefix("url") {
                return Some(url.trim_start_matches([' ', '=']).trim().to_string());
            }
        }
    }
    None
}

// ---------------------------------------------------------------- add / init

pub fn add(ctx: &Ctx, items: &[String]) -> CmdResult {
    let step = ui::step("Loading selected content");
    for item in items {
        ctx.lib.resolve_item(item)?;
    }
    step.done();
    let (mode, tools) = match &ctx.tools {
        Some(t) => (ToolMode::Explicit, t.clone()),
        None => {
            let step = ui::step("Detecting AI tools");
            let detected = tools::detect(ctx.scope, &ctx.root);
            if detected.is_empty() {
                return Err(no_tools_error(ctx.scope, &ctx.root));
            }
            step.done();
            (ToolMode::Auto, detected)
        }
    };
    let _lock = Lock::acquire(ctx.dry_run)?;
    let mut reg = Registry::load()?;
    let idx = reg.get_or_insert(ctx.scope, &ctx.root);
    let inst = &mut reg.installations[idx];
    if inst.remote.is_none() {
        inst.remote = git_remote(&ctx.root);
    }
    header(ctx, ctx.scope, &ctx.root);
    println!(
        "  tools: {} ({})",
        tool_list(&tools),
        if mode == ToolMode::Auto {
            "auto-detected"
        } else {
            "explicit"
        }
    );
    for item in items {
        if let Some(note) = merge_selection(inst, item, mode, &tools) {
            println!("  note: {note}");
        }
    }
    let detected_before = tools::detect(ctx.scope, &ctx.root);
    let allow = if mode == ToolMode::Explicit {
        tools.clone()
    } else {
        Vec::new()
    };
    let step = ui::step("Installing content");
    let report = reconcile(
        &ctx.lib,
        inst,
        &Options {
            update: false,
            prune: None,
            tools: ctx.tools.clone(),
            allow_undetected: allow,
            dry_run: ctx.dry_run,
        },
    );
    step.finish(report.error.is_none());
    if !ctx.dry_run && mode == ToolMode::Explicit {
        for t in &tools {
            if !detected_before.contains(t)
                && t.detected(ctx.scope, &ctx.root)
                && !inst.created_tools.contains(t)
            {
                inst.created_tools.push(*t);
            }
        }
    }
    finish(&mut reg, ctx, &report)
}

fn prompt(question: &str) -> Result<String, String> {
    print!("{question}");
    std::io::stdout().flush().map_err(|e| e.to_string())?;
    let mut line = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    Ok(line.trim().to_string())
}

fn split_words(s: &str) -> Vec<String> {
    s.split([',', ' '])
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

pub fn init(mut ctx: Ctx, items: &[String]) -> CmdResult {
    let interactive = std::io::stdin().is_terminal();
    let detected = tools::detect(ctx.scope, &ctx.root);
    println!("Initializing Roy for {} {}", ctx.scope, ctx.root.display());
    println!("  detected tools: {}", tool_list(&detected));

    if ctx.tools.is_none() && detected.is_empty() {
        if !interactive {
            return Err(no_tools_error(ctx.scope, &ctx.root));
        }
        let answer = prompt(
            "No tool configuration found. Install for which tools? (claude, cursor, codex): ",
        )?;
        let mut chosen = Vec::new();
        for w in split_words(&answer) {
            match ALL_TOOLS.iter().find(|t| t.to_string() == w) {
                Some(t) => chosen.push(*t),
                None => return Err(format!("unknown tool '{w}'")),
            }
        }
        if chosen.is_empty() {
            println!("Nothing selected.");
            return Ok(0);
        }
        ctx.tools = Some(chosen);
    }

    let items = if !items.is_empty() {
        items.to_vec()
    } else if interactive {
        println!("Available categories:");
        for c in ctx.lib.categories.values() {
            println!(
                "  {:<10} {} ({} components)",
                c.name,
                c.description,
                c.components.len()
            );
        }
        let answer = prompt(
            "Install which categories or components? (e.g. android ai, or android/debugging): ",
        )?;
        split_words(&answer)
    } else {
        return Err("specify what to install, e.g. `roy init android ai` (see `roy list`)".into());
    };
    if items.is_empty() {
        println!("Nothing selected.");
        return Ok(0);
    }
    add(&ctx, &items)
}

// ------------------------------------------------------------ sync / update

/// Adds newly detected tools to automatic selections. Returns the new tools.
fn expand_auto(inst: &mut Installation, filter: &Option<Vec<Tool>>) -> Vec<Tool> {
    let detected: Vec<Tool> = tools::detect(inst.scope, &inst.root)
        .into_iter()
        .filter(|t| !inst.created_tools.contains(t))
        .collect();
    let mut added = Vec::new();
    for sel in inst
        .selections
        .iter_mut()
        .filter(|s| s.mode == ToolMode::Auto)
    {
        for &t in &detected {
            if filter.as_ref().is_some_and(|f| !f.contains(&t)) {
                continue;
            }
            if !sel.tools.contains(&t) {
                sel.tools.push(t);
                sel.tools.sort();
                if !added.contains(&t) {
                    added.push(t);
                }
            }
        }
    }
    added
}

fn missing_installation(scope: Scope, root: &Path) -> String {
    format!(
        "no Roy installation is registered for {scope} {}.\nRun `roy add <category>` to install content, or `roy adopt` if Roy content is already committed here.",
        root.display()
    )
}

pub fn sync(ctx: &Ctx) -> CmdResult {
    let _lock = Lock::acquire(ctx.dry_run)?;
    let mut reg = Registry::load()?;
    let idx = reg
        .find(ctx.scope, &ctx.root)
        .ok_or_else(|| missing_installation(ctx.scope, &ctx.root))?;
    let report = sync_or_update(ctx, &mut reg.installations[idx], false, true);
    finish(&mut reg, ctx, &report)
}

fn sync_or_update(ctx: &Ctx, inst: &mut Installation, update: bool, sync: bool) -> Report {
    header(ctx, inst.scope, &inst.root);
    if sync {
        let step = ui::step("Detecting AI tools");
        let added = expand_auto(inst, &ctx.tools);
        step.done();
        if !added.is_empty() {
            println!("  newly detected tools: {}", tool_list(&added));
        }
        let explicit: Vec<&str> = inst
            .selections
            .iter()
            .filter(|s| s.mode == ToolMode::Explicit)
            .map(|s| s.item.as_str())
            .collect();
        if !explicit.is_empty() {
            println!(
                "  explicit tool selection kept for: {}",
                explicit.join(", ")
            );
        }
    }
    let step = ui::step(if update {
        "Updating content"
    } else {
        "Synchronizing content"
    });
    let report = reconcile(
        &ctx.lib,
        inst,
        &Options {
            update,
            prune: if update { Some(None) } else { None },
            tools: ctx.tools.clone(),
            allow_undetected: Vec::new(),
            dry_run: ctx.dry_run,
        },
    );
    step.finish(report.error.is_none());
    report
}

pub fn update(ctx: &Ctx, no_sync: bool, all: bool) -> CmdResult {
    let _lock = Lock::acquire(ctx.dry_run)?;
    let mut reg = Registry::load()?;
    let indices: Vec<usize> = if all {
        (0..reg.installations.len()).collect()
    } else {
        vec![reg
            .find(ctx.scope, &ctx.root)
            .ok_or_else(|| missing_installation(ctx.scope, &ctx.root))?]
    };
    if indices.is_empty() {
        println!("No Roy installations registered.");
        return Ok(0);
    }
    let mut errors = Vec::new();
    for idx in indices {
        let inst = &mut reg.installations[idx];
        if !inst.root.is_dir() {
            println!(
                "{} {}\n  skipped: directory no longer exists (registry kept)",
                inst.scope,
                inst.root.display()
            );
            continue;
        }
        let report = sync_or_update(ctx, inst, true, !no_sync);
        report.print(ctx.dry_run);
        if let Some(e) = report.error {
            errors.push(e);
        }
    }
    if !ctx.dry_run {
        reg.prune_empty();
        reg.save()?;
    }
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    Ok(0)
}

// ------------------------------------------------------------------ remove

pub fn remove(ctx: &Ctx, items: &[String]) -> CmdResult {
    let _lock = Lock::acquire(ctx.dry_run)?;
    let mut reg = Registry::load()?;
    let idx = reg
        .find(ctx.scope, &ctx.root)
        .ok_or_else(|| missing_installation(ctx.scope, &ctx.root))?;
    let inst = &mut reg.installations[idx];
    header(ctx, ctx.scope, &ctx.root);
    for item in items {
        let matches = |s: &Selection| s.item == *item || s.item.starts_with(&format!("{item}/"));
        if !inst.selections.iter().any(matches) {
            if let Some(cat) = item.split_once('/').map(|(c, _)| c) {
                if inst.selections.iter().any(|s| s.item == cat) {
                    return Err(format!(
                        "{item} is installed as part of category '{cat}'. Remove '{cat}' (and re-add the components you want to keep)."
                    ));
                }
            }
            return Err(format!(
                "'{item}' is not installed in {} {}",
                ctx.scope,
                ctx.root.display()
            ));
        }
        match &ctx.tools {
            None => inst.selections.retain(|s| !matches(s)),
            Some(filter) => {
                for sel in inst.selections.iter_mut().filter(|s| matches(s)) {
                    sel.tools.retain(|t| !filter.contains(t));
                    if sel.mode == ToolMode::Auto && !sel.tools.is_empty() {
                        println!(
                            "  note: {} is now restricted to {} so it is not re-synced to {}",
                            sel.item,
                            tool_list(&sel.tools),
                            tool_list(filter)
                        );
                        sel.mode = ToolMode::Explicit;
                    }
                }
                inst.selections.retain(|s| !s.tools.is_empty());
            }
        }
    }
    let report = reconcile(
        &ctx.lib,
        inst,
        &Options {
            update: false,
            prune: Some(Some(items.to_vec())),
            tools: ctx.tools.clone(),
            allow_undetected: Vec::new(),
            dry_run: ctx.dry_run,
        },
    );
    finish(&mut reg, ctx, &report)
}

// -------------------------------------------------------------------- list

pub fn list(ctx: &Ctx) -> CmdResult {
    println!(
        "Available content ({}, roy {}):",
        ctx.lib.source,
        env!("CARGO_PKG_VERSION")
    );
    for cat in ctx.lib.categories.values() {
        println!("\n{} — {}", cat.name, cat.description);
        for id in &cat.components {
            let c = &ctx.lib.components[id];
            let support: Vec<String> = ALL_TOOLS
                .iter()
                .map(|&t| match tools::render(c, t, ctx.scope) {
                    Ok(_) => t.to_string(),
                    Err(_) => format!("{t}: unsupported"),
                })
                .collect();
            println!(
                "  {:<32} {:<8} {:<6} [{}]",
                c.id,
                c.kind.to_string(),
                c.version,
                support.join(", ")
            );
            println!("  {:<32} {}", "", c.description);
        }
    }
    let reg = Registry::load()?;
    println!();
    match reg.find(ctx.scope, &ctx.root) {
        None => println!(
            "Installed ({} {}): nothing registered",
            ctx.scope,
            ctx.root.display()
        ),
        Some(i) => {
            let inst = &reg.installations[i];
            println!("Installed ({} {}):", ctx.scope, ctx.root.display());
            for s in &inst.selections {
                let mode = if s.mode == ToolMode::Auto {
                    "auto"
                } else {
                    "explicit"
                };
                println!("  {:<32} {:<8} {}", s.item, mode, tool_list(&s.tools));
            }
            let mut per_component: BTreeMap<(&str, Tool), &str> = BTreeMap::new();
            for f in &inst.files {
                per_component.insert((f.component.as_str(), f.tool), f.version.as_str());
            }
            println!("  {} managed file(s):", inst.files.len());
            for ((comp, tool), version) in per_component {
                let latest = ctx.lib.components.get(comp).map(|c| c.version.as_str());
                let status = match latest {
                    Some(v) if v == version => String::new(),
                    Some(v) => format!(" (update available: {v})"),
                    None => " (no longer in library)".into(),
                };
                println!("    {comp:<30} {:<7} {version}{status}", tool.to_string());
            }
        }
    }
    Ok(0)
}

// ------------------------------------------------------------------ doctor

pub fn doctor(ctx: &Ctx) -> CmdResult {
    let mut problems = 0;
    println!(
        "roy {} ({}-{})",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    if let Ok(exe) = std::env::current_exe() {
        println!("  binary:   {}", exe.display());
    }
    println!(
        "  content:  {} ({} categories, {} components)",
        ctx.lib.source,
        ctx.lib.categories.len(),
        ctx.lib.components.len()
    );
    let reg_path = registry::registry_path()?;
    let reg = match Registry::load() {
        Ok(r) => {
            println!(
                "  registry: {} ({} installation(s))",
                reg_path.display(),
                r.installations.len()
            );
            r
        }
        Err(e) => {
            println!("  registry: ERROR {e}");
            return Ok(1);
        }
    };
    let lock = registry::config_dir()?.join("registry.lock");
    if let Ok(f) = std::fs::File::open(&lock) {
        if matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)) {
            println!("  warning: another roy process holds {}", lock.display());
        }
    }

    let detected = tools::detect(ctx.scope, &ctx.root);
    println!("\n{} {}", ctx.scope, ctx.root.display());
    println!("  detected tools: {}", tool_list(&detected));
    if ctx.scope == Scope::Project
        && !detected.contains(&Tool::Codex)
        && ctx.root.join("AGENTS.md").exists()
    {
        println!("  hint: AGENTS.md found; Codex is only auto-detected via .codex/ or .agents/. Use --tool codex to target it.");
    }
    let Some(idx) = reg.find(ctx.scope, &ctx.root) else {
        println!("  no Roy installation registered here.");
        if ALL_TOOLS
            .iter()
            .any(|t| t.containers().iter().any(|c| ctx.root.join(c).is_dir()))
        {
            println!("  hint: if this repository already contains Roy content (e.g. a fresh clone), run `roy adopt`.");
        }
        return Ok(problems);
    };
    let inst = &reg.installations[idx];
    for s in &inst.selections {
        let mode = if s.mode == ToolMode::Auto {
            "auto"
        } else {
            "explicit"
        };
        println!("  selected: {} [{mode}: {}]", s.item, tool_list(&s.tools));
        if s.mode == ToolMode::Auto {
            let new: Vec<Tool> = detected
                .iter()
                .copied()
                .filter(|t| !s.tools.contains(t) && !inst.created_tools.contains(t))
                .collect();
            if !new.is_empty() {
                println!(
                    "    unsynchronized tool(s) detected: {}; run `roy sync`",
                    tool_list(&new)
                );
                problems += 1;
            }
        }
        let gone: Vec<Tool> = s
            .tools
            .iter()
            .copied()
            .filter(|t| !detected.contains(t))
            .collect();
        if !gone.is_empty() {
            println!(
                "    configuration no longer detected for {}; content is left in place",
                tool_list(&gone)
            );
        }
    }
    let (mut missing, mut modified, mut outdated) = (0, 0, 0);
    for f in &inst.files {
        match inspect(&inst.root.join(&f.path)) {
            Existing::Missing => {
                println!("  missing:  {} ({})", f.path, f.component);
                missing += 1;
            }
            Existing::File(sha) if sha != f.sha256 => {
                println!(
                    "  modified: {} (local changes; updates will skip it)",
                    f.path
                );
                modified += 1;
            }
            Existing::Other => {
                println!("  invalid:  {} is no longer a regular file", f.path);
                modified += 1;
            }
            Existing::File(_) => {}
        }
        if let Some(c) = ctx.lib.components.get(&f.component) {
            if c.version != f.version {
                outdated += 1;
            }
        }
    }
    println!(
        "  managed files: {} ({} missing, {} modified, {} with updates available)",
        inst.files.len(),
        missing,
        modified,
        outdated
    );
    if missing + outdated > 0 {
        println!("  run `roy update` to restore missing files and apply updates");
        problems += 1;
    }
    Ok(if problems > 0 { 1 } else { 0 })
}

// ------------------------------------------------------------------- adopt

pub fn adopt(ctx: &Ctx) -> CmdResult {
    let (mode, tools) = match &ctx.tools {
        Some(t) => (ToolMode::Explicit, t.clone()),
        None => {
            let d = tools::detect(ctx.scope, &ctx.root);
            if d.is_empty() {
                return Err(no_tools_error(ctx.scope, &ctx.root));
            }
            (ToolMode::Auto, d)
        }
    };
    let _lock = Lock::acquire(ctx.dry_run)?;
    let mut reg = Registry::load()?;
    let idx = reg.get_or_insert(ctx.scope, &ctx.root);
    let inst = &mut reg.installations[idx];
    if inst.remote.is_none() {
        inst.remote = git_remote(&ctx.root);
    }
    header(ctx, ctx.scope, &ctx.root);
    let mut report = Report::default();
    let mut adopted_files = Vec::new();
    // tool -> component ids found intact
    let mut found: BTreeMap<Tool, Vec<String>> = BTreeMap::new();
    for &tool in &tools {
        for c in ctx.lib.components.values() {
            let Ok(files) = tools::render(c, tool, ctx.scope) else {
                continue;
            };
            let states: Vec<(String, bool, bool)> = files
                .iter()
                .map(|f| {
                    let st = inspect(&ctx.root.join(&f.path));
                    let present = !matches!(st, Existing::Missing);
                    let identical =
                        matches!(st, Existing::File(ref h) if *h == sha256_hex(&f.bytes));
                    (f.path.clone(), present, identical)
                })
                .collect();
            if !states.iter().any(|s| s.1) {
                continue;
            }
            if states.iter().all(|s| s.2) {
                found.entry(tool).or_default().push(c.id.clone());
                for (f, _) in files.iter().zip(&states) {
                    if inst.file(&f.path).is_none() {
                        report.lines.push(crate::install::Line {
                            verb: Verb::Adopt,
                            tool,
                            subject: f.path.clone(),
                            detail: format!("{} {}", c.id, c.version),
                        });
                        adopted_files.push(registry::ManagedFile {
                            path: f.path.clone(),
                            tool,
                            component: c.id.clone(),
                            version: c.version.clone(),
                            sha256: sha256_hex(&f.bytes),
                        });
                    }
                }
            } else {
                let path = &states.iter().find(|s| s.1).unwrap().0;
                report.lines.push(crate::install::Line {
                    verb: Verb::Conflict,
                    tool,
                    subject: path.clone(),
                    detail: format!(
                        "{} found but does not match Roy {} exactly; not adopted (ownership is never claimed by name)",
                        c.id, c.version
                    ),
                });
            }
        }
    }
    // Collapse to category selections where every supported component was found.
    for (tool, ids) in &found {
        for cat in ctx.lib.categories.values() {
            let supported: Vec<&String> = cat
                .components
                .iter()
                .filter(|id| tools::render(&ctx.lib.components[*id], *tool, ctx.scope).is_ok())
                .collect();
            let present: Vec<&String> = supported
                .iter()
                .copied()
                .filter(|id| ids.contains(id))
                .collect();
            if present.is_empty() {
                continue;
            }
            if present.len() == supported.len() {
                merge_selection(inst, &cat.name, mode, &[*tool]);
            } else {
                for id in present {
                    merge_selection(inst, id, mode, &[*tool]);
                }
            }
        }
    }
    if !ctx.dry_run {
        for f in adopted_files {
            inst.files.retain(|x| x.path != f.path);
            inst.files.push(f);
        }
    }
    if found.is_empty() {
        println!("  no Roy content matching this Roy version was found");
    }
    finish(&mut reg, ctx, &report)
}
