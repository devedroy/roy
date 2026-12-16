use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::ops::Range;
use std::path::Path;

use crate::content::{Kind, Library};
use crate::fsutil::{atomic_write_with_permissions, sha256_hex};
use crate::registry::Lock;
use crate::tools::Tool;

const OPEN: &str = "<!-- roy:codex-rules";
const CLOSE: &str = "<!-- /roy:codex-rules";
const MARKER_SUFFIX: &str = " -->\n";
const HASH_PREFIX: &str = " v1 sha256=";
const MAX_DOCUMENT_BYTES: usize = 32 * 1024;
const UNSAFE_BLOCK: &str =
    "AGENTS.md has a modified or malformed Roy block; review it manually. No files were changed.";

pub fn run(root: &Path, items: &[String], apply: bool, remove: bool) -> Result<i32, String> {
    let path = root.join("AGENTS.md");
    reject_override(root, remove)?;
    let (original, prior_permissions) = read_document(&path)?;
    let existing = locate_block(&original)?;
    let replacement = if remove {
        String::new()
    } else {
        let body = render_rules(&Library::load()?, items)?;
        format!(
            "{OPEN}{HASH_PREFIX}{}{MARKER_SUFFIX}{body}{CLOSE}{MARKER_SUFFIX}",
            sha256_hex(body.as_bytes())
        )
    };

    let range = existing.clone().unwrap_or(original.len()..original.len());
    let separator = if replacement.is_empty() || range.start == 0 {
        ""
    } else {
        "\n\n"
    };
    let next = format!(
        "{}{separator}{replacement}{}",
        &original[..range.start],
        &original[range.end..]
    );
    if next == original {
        println!("Codex rules are already up to date in {}.", path.display());
        return Ok(0);
    }
    if !remove && next.len() > MAX_DOCUMENT_BYTES {
        return Err("the result would exceed Codex's default 32 KiB instruction budget".into());
    }
    if !apply {
        let action = if remove {
            "remove"
        } else if existing.is_some() {
            "replace"
        } else {
            "add"
        };
        println!(
            "Would {action} the Roy block in {}. No files changed.",
            path.display()
        );
        if remove {
            print!("{}", &original[range]);
        } else {
            print!("{replacement}");
        }
        println!("Use --apply to write this change.");
        return Ok(0);
    }

    let _lock = Lock::acquire(false)?;
    reject_override(root, remove)?;
    let (current, permissions) = read_document(&path)?;
    if current != original || permissions.is_some() != prior_permissions.is_some() {
        return Err("AGENTS.md changed while Roy was running; preview the change again".into());
    }
    atomic_write_with_permissions(&path, next.as_bytes(), permissions)
        .map_err(|err| format!("writing {}: {err}", path.display()))?;
    println!(
        "Updated {}. Start a new Codex session to load instructions.",
        path.display()
    );
    Ok(0)
}

fn reject_override(root: &Path, remove: bool) -> Result<(), String> {
    if remove {
        return Ok(());
    }
    let path = root.join("AGENTS.override.md");
    match fs::symlink_metadata(&path) {
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("reading {}: {err}", path.display())),
        Ok(_) => Err("AGENTS.override.md takes precedence; Roy left both files untouched".into()),
    }
}

fn read_document(path: &Path) -> Result<(String, Option<fs::Permissions>), String> {
    match fs::symlink_metadata(path) {
        Err(err) if err.kind() == ErrorKind::NotFound => Ok((String::new(), None)),
        Err(err) => Err(format!("reading {}: {err}", path.display())),
        Ok(meta) if meta.is_file() => {
            let text = fs::read_to_string(path)
                .map_err(|err| format!("reading {}: {err}", path.display()))?;
            Ok((text, Some(meta.permissions())))
        }
        Ok(_) => Err(format!(
            "{} is not a regular file; Roy will not follow symlinks",
            path.display()
        )),
    }
}

fn locate_block(document: &str) -> Result<Option<Range<usize>>, String> {
    let invalid = || UNSAFE_BLOCK.to_string();
    let mut starts = document.match_indices(OPEN);
    let mut ends = document.match_indices(CLOSE);
    let (start, end) = match (starts.next(), ends.next()) {
        (None, None) => return Ok(None),
        (Some((start, _)), Some((end, _))) if start < end => (start, end),
        _ => return Err(invalid()),
    };
    if starts.next().is_some() || ends.next().is_some() {
        return Err(invalid());
    }
    let (hash, body) = document[start + OPEN.len()..end]
        .strip_prefix(HASH_PREFIX)
        .and_then(|rest| rest.split_once(MARKER_SUFFIX))
        .ok_or_else(invalid)?;
    let closing = format!("{CLOSE}{MARKER_SUFFIX}");
    if !document[end..].starts_with(&closing) || hash != sha256_hex(body.as_bytes()) {
        return Err(invalid());
    }
    let start = if start == 0 {
        0
    } else if document[..start].ends_with("\n\n") {
        start - 2
    } else {
        return Err(invalid());
    };
    Ok(Some(start..end + closing.len()))
}

fn render_rules(lib: &Library, items: &[String]) -> Result<String, String> {
    let mut selected = BTreeSet::new();
    for item in items {
        selected.extend(lib.resolve_item(item)?);
    }

    let mut body = String::from(
        "## Roy coding rules\n\nUse these defaults only where project-specific guidance does not say otherwise.\n",
    );
    let mut count = 0;
    for id in selected {
        let rule = &lib.components[&id];
        if rule.kind != Kind::Rule {
            eprintln!("Skipping {id}: not a rule.");
            continue;
        }
        if !rule.globs.is_empty() {
            eprintln!(
                "Skipping {id}: file-scoped rules cannot be copied into repository-wide instructions."
            );
            continue;
        }
        if rule
            .tools
            .as_ref()
            .is_some_and(|tools| !tools.contains(&Tool::Codex))
        {
            eprintln!("Skipping {id}: the manifest excludes Codex.");
            continue;
        }
        if rule.body.contains(OPEN) || rule.body.contains(CLOSE) {
            return Err(format!("{id} contains a reserved Roy marker"));
        }
        body.push('\n');
        body.push_str(rule.body.trim_end());
        body.push('\n');
        count += 1;
    }
    if count == 0 {
        return Err("no selected repository-wide rules are available for Codex".into());
    }
    Ok(body)
}
