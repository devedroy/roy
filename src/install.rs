//! Managed-copy engine: compares desired content with disk and the registry,
//! then creates, updates, adopts or removes only files Roy can prove it owns.
//!
//! Decision table for each desired file:
//!
//! | on disk                       | registry record | action                              |
//! |-------------------------------|-----------------|-------------------------------------|
//! | missing                       | any             | create                              |
//! | identical to desired content  | none            | adopt (content match, not name)     |
//! | identical to desired content  | some            | up to date                          |
//! | matches recorded checksum     | some            | update (only when updating)         |
//! | differs from record           | some            | keep local modification (conflict)  |
//! | exists, differs               | none            | unmanaged file (conflict)           |
//! | directory / symlink           | any             | conflict                            |
//!
//! Stale records (no longer desired) are removed only if the file is unchanged.

use std::collections::BTreeSet;
use std::path::Path;

use crate::content::Library;
use crate::fsutil::{
    atomic_write, check_destination, inspect, prune_empty_dirs, sha256_hex, Existing,
};
use crate::registry::{Installation, ManagedFile};
use crate::tools::{self, Tool};

pub struct Options {
    /// Replace unmodified managed files with newer content.
    pub update: bool,
    /// Remove managed files that are no longer selected. `Some(items)` limits
    /// pruning to components matching those selection items.
    pub prune: Option<Option<Vec<String>>>,
    /// Restrict all changes to these tools.
    pub tools: Option<Vec<Tool>>,
    /// Tools that may be installed even if their configuration is not detected
    /// (explicit `--tool` on `add`/`init`).
    pub allow_undetected: Vec<Tool>,
    pub dry_run: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Create,
    Restore,
    Update,
    Adopt,
    Remove,
    Conflict,
    Modified,
    Released,
    Skipped,
}

impl Verb {
    fn label(self, dry_run: bool) -> &'static str {
        match (self, dry_run) {
            (Verb::Create, false) => "created",
            (Verb::Create, true) => "would create",
            (Verb::Restore, false) => "restored",
            (Verb::Restore, true) => "would restore",
            (Verb::Update, false) => "updated",
            (Verb::Update, true) => "would update",
            (Verb::Adopt, false) => "adopted",
            (Verb::Adopt, true) => "would adopt",
            (Verb::Remove, false) => "removed",
            (Verb::Remove, true) => "would remove",
            (Verb::Released, false) => "released",
            (Verb::Released, true) => "would release",
            (Verb::Conflict, _) => "CONFLICT",
            (Verb::Modified, _) => "MODIFIED",
            (Verb::Skipped, _) => "skipped",
        }
    }
}

pub struct Line {
    pub verb: Verb,
    pub tool: Tool,
    pub subject: String,
    pub detail: String,
}

#[derive(Default)]
pub struct Report {
    pub lines: Vec<Line>,
    pub outdated: usize,
    pub up_to_date: usize,
    pub error: Option<String>,
}

impl Report {
    fn push(
        &mut self,
        verb: Verb,
        tool: Tool,
        subject: impl Into<String>,
        detail: impl Into<String>,
    ) {
        self.lines.push(Line {
            verb,
            tool,
            subject: subject.into(),
            detail: detail.into(),
        });
    }

    pub fn count(&self, verb: Verb) -> usize {
        self.lines.iter().filter(|l| l.verb == verb).count()
    }

    pub fn print(&self, dry_run: bool) {
        for l in &self.lines {
            let detail = if l.detail.is_empty() {
                String::new()
            } else {
                format!("  ({})", l.detail)
            };
            println!(
                "  {:<14} {:<7} {}{detail}",
                l.verb.label(dry_run),
                l.tool.to_string(),
                l.subject
            );
        }
        let mut parts = Vec::new();
        for (verb, word) in [
            (Verb::Create, "created"),
            (Verb::Restore, "restored"),
            (Verb::Update, "updated"),
            (Verb::Adopt, "adopted"),
            (Verb::Remove, "removed"),
            (Verb::Released, "released"),
        ] {
            let n = self.count(verb);
            if n > 0 {
                parts.push(format!("{n} {word}"));
            }
        }
        if self.up_to_date > 0 {
            parts.push(format!("{} up to date", self.up_to_date));
        }
        let conflicts = self.count(Verb::Conflict) + self.count(Verb::Modified);
        if conflicts > 0 {
            parts.push(format!("{conflicts} conflict(s) left untouched"));
        }
        let skipped = self.count(Verb::Skipped);
        if skipped > 0 {
            parts.push(format!("{skipped} skipped"));
        }
        if parts.is_empty() {
            parts.push("nothing to do".into());
        }
        let prefix = if dry_run { "dry run: " } else { "" };
        println!("  {prefix}{}", parts.join(", "));
        if self.outdated > 0 {
            println!(
                "  {} managed file(s) have newer content available; run `roy update`",
                self.outdated
            );
        }
        if conflicts > 0 {
            println!("  Conflicting files were not changed. Resolve them manually, or move them aside and re-run.");
        }
    }
}

struct Desired {
    path: String,
    tool: Tool,
    component: String,
    version: String,
    bytes: Vec<u8>,
}

fn record_matches_items(component: &str, items: &[String]) -> bool {
    items
        .iter()
        .any(|i| component == i || component.starts_with(&format!("{i}/")))
}

pub fn reconcile(lib: &Library, inst: &mut Installation, opts: &Options) -> Report {
    let mut report = Report::default();
    let root = inst.root.clone();
    let scope = inst.scope;
    // A user's own home may symlink tool directories (dotfile managers); a
    // project checkout might be hostile, so symlinked directories are refused there.
    let global = scope == crate::tools::Scope::Global;
    let in_filter = |t: Tool| opts.tools.as_ref().is_none_or(|f| f.contains(&t));

    // 1. Compute desired files from selections.
    let mut desired: Vec<Desired> = Vec::new();
    let mut noted: BTreeSet<(Tool, String)> = BTreeSet::new();
    let mut undetected: BTreeSet<Tool> = BTreeSet::new();
    let mut unresolved: Vec<String> = Vec::new();
    for sel in &inst.selections {
        let ids = match lib.resolve_item(&sel.item) {
            Ok(ids) => ids,
            Err(_) => {
                // Keep (never prune) files of items the current library lacks,
                // e.g. after installing an older Roy or a partial ROY_CONTENT_DIR.
                unresolved.push(sel.item.clone());
                for &t in sel.tools.iter().filter(|t| in_filter(**t)) {
                    if noted.insert((t, sel.item.clone())) {
                        report.push(
                            Verb::Skipped,
                            t,
                            &sel.item,
                            "no longer in the content library",
                        );
                    }
                }
                continue;
            }
        };
        for &tool in &sel.tools {
            if !in_filter(tool) {
                continue;
            }
            if !tool.detected(scope, &root) && !opts.allow_undetected.contains(&tool) {
                undetected.insert(tool);
                continue;
            }
            for id in &ids {
                let c = &lib.components[id];
                match tools::render(c, tool, scope) {
                    Ok(files) => {
                        for f in files {
                            if !desired.iter().any(|d| d.path == f.path) {
                                desired.push(Desired {
                                    path: f.path,
                                    tool,
                                    component: c.id.clone(),
                                    version: c.version.clone(),
                                    bytes: f.bytes,
                                });
                            }
                        }
                    }
                    Err(reason) => {
                        if noted.insert((tool, c.id.clone())) {
                            report.push(
                                Verb::Skipped,
                                tool,
                                format!("{} ({})", c.id, c.kind),
                                reason,
                            );
                        }
                    }
                }
            }
        }
    }
    for tool in &undetected {
        report.push(
            Verb::Skipped,
            *tool,
            "all content",
            "tool configuration no longer detected; nothing removed, registry kept",
        );
    }

    // 2. Reconcile each desired file.
    for d in &desired {
        if report.error.is_some() {
            break;
        }
        let full = root.join(&d.path);
        let want = sha256_hex(&d.bytes);
        let record = inst.file(&d.path).cloned();
        let subject = d.path.clone();
        let comp = format!("{} {}", d.component, d.version);
        if let Err(reason) = check_destination(&root, &d.path, d.tool.containers(), global) {
            report.push(Verb::Conflict, d.tool, &subject, reason);
            continue;
        }
        let write = |inst: &mut Installation, report: &mut Report, verb: Verb, detail: String| {
            if !opts.dry_run {
                if let Err(e) = atomic_write(&full, &d.bytes) {
                    report.error = Some(format!("writing {}: {e}", full.display()));
                    return;
                }
                upsert(inst, d, &want);
            }
            report.push(verb, d.tool, &subject, detail);
        };
        match inspect(&full) {
            Existing::Missing => {
                let verb = if record.is_some() {
                    Verb::Restore
                } else {
                    Verb::Create
                };
                write(inst, &mut report, verb, comp);
            }
            Existing::File(have) if have == want => {
                if record.is_none() {
                    if !opts.dry_run {
                        upsert(inst, d, &want);
                    }
                    report.push(
                        Verb::Adopt,
                        d.tool,
                        &subject,
                        format!("{comp}; identical content already present"),
                    );
                } else {
                    if !opts.dry_run {
                        upsert(inst, d, &want);
                    }
                    report.up_to_date += 1;
                }
            }
            Existing::File(have) => match record {
                Some(r) if r.sha256 == have => {
                    if opts.update {
                        write(
                            inst,
                            &mut report,
                            Verb::Update,
                            format!("{} {} -> {}", d.component, r.version, d.version),
                        );
                    } else {
                        report.outdated += 1;
                    }
                }
                Some(r) => report.push(
                    Verb::Modified,
                    d.tool,
                    &subject,
                    format!(
                        "locally modified since Roy installed {} {}; your changes are preserved",
                        r.component, r.version
                    ),
                ),
                None => report.push(
                    Verb::Conflict,
                    d.tool,
                    &subject,
                    "existing file is not managed by Roy; left unchanged",
                ),
            },
            Existing::Other => report.push(
                Verb::Conflict,
                d.tool,
                &subject,
                "path is a directory, symlink or unreadable; left unchanged",
            ),
        }
    }

    // 3. Prune stale records.
    if let (Some(limit), None) = (&opts.prune, &report.error) {
        let stale: Vec<ManagedFile> = inst
            .files
            .iter()
            .filter(|f| in_filter(f.tool))
            .filter(|f| !undetected.contains(&f.tool))
            .filter(|f| !desired.iter().any(|d| d.path == f.path))
            .filter(|f| !record_matches_items(&f.component, &unresolved))
            .filter(|f| {
                limit
                    .as_ref()
                    .is_none_or(|items| record_matches_items(&f.component, items))
            })
            .cloned()
            .collect();
        for f in stale {
            let full = root.join(&f.path);
            if let Err(reason) = check_destination(&root, &f.path, f.tool.containers(), global) {
                report.push(
                    Verb::Conflict,
                    f.tool,
                    &f.path,
                    format!("{reason}; not removed"),
                );
                continue;
            }
            match inspect(&full) {
                Existing::Missing => {
                    if !opts.dry_run {
                        forget(inst, &f.path);
                    }
                }
                Existing::File(have) if have == f.sha256 => {
                    if !opts.dry_run {
                        if let Err(e) = std::fs::remove_file(&full) {
                            report.error = Some(format!("removing {}: {e}", full.display()));
                            break;
                        }
                        forget(inst, &f.path);
                        prune_empty_dirs(full.parent().unwrap(), &stop_dir(&root, f.tool, &f.path));
                    }
                    report.push(
                        Verb::Remove,
                        f.tool,
                        &f.path,
                        format!("{} {}", f.component, f.version),
                    );
                }
                _ => {
                    if !opts.dry_run {
                        forget(inst, &f.path);
                    }
                    report.push(
                        Verb::Released,
                        f.tool,
                        &f.path,
                        "locally modified; left in place and no longer managed by Roy",
                    );
                }
            }
        }
    }

    if !opts.dry_run {
        inst.updated_at = crate::registry::now();
    }
    report
}

fn upsert(inst: &mut Installation, d: &Desired, sha: &str) {
    let rec = ManagedFile {
        path: d.path.clone(),
        tool: d.tool,
        component: d.component.clone(),
        version: d.version.clone(),
        sha256: sha.to_string(),
    };
    match inst.files.iter_mut().find(|f| f.path == d.path) {
        Some(f) => *f = rec,
        None => inst.files.push(rec),
    }
}

fn forget(inst: &mut Installation, path: &str) {
    inst.files.retain(|f| f.path != path);
}

/// Directory at which empty-directory pruning stops for a removed file.
fn stop_dir(root: &Path, tool: Tool, path: &str) -> std::path::PathBuf {
    tool.containers()
        .iter()
        .find(|c| path.starts_with(&format!("{c}/")))
        .map(|c| root.join(c))
        .unwrap_or_else(|| root.to_path_buf())
}
