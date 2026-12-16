//! Safe filesystem helpers: checksums, atomic writes, conservative removal.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// State of a destination path, without following a final symlink.
pub enum Existing {
    Missing,
    File(String),
    /// Directory, symlink or unreadable entry: never written through or claimed.
    Other,
}

pub fn inspect(path: &Path) -> Existing {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Existing::Missing,
        Err(_) => Existing::Other,
        Ok(m) if m.file_type().is_file() => match fs::read(path) {
            Ok(bytes) => Existing::File(sha256_hex(&bytes)),
            Err(_) => Existing::Other,
        },
        Ok(_) => Existing::Other,
    }
}

/// Checks that `rel` is a plain relative path inside one of `containers` and
/// (unless `allow_symlinks`) that no existing directory between `root` and the
/// file is a symlink, so writes and removals cannot be redirected elsewhere.
pub fn check_destination(
    root: &Path,
    rel: &str,
    containers: &[&str],
    allow_symlinks: bool,
) -> Result<(), String> {
    let plain = Path::new(rel)
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)));
    if !plain || !containers.iter().any(|c| rel.starts_with(&format!("{c}/"))) {
        return Err("destination is outside the tool's managed directories".into());
    }
    let mut dir = root.to_path_buf();
    let parent_components: Vec<_> = Path::new(rel).components().collect();
    for c in &parent_components[..parent_components.len() - 1] {
        dir.push(c);
        match fs::symlink_metadata(&dir) {
            Ok(m) if m.file_type().is_symlink() && !allow_symlinks => {
                return Err(format!(
                    "{} is a symlink; Roy does not write through symlinked directories",
                    dir.strip_prefix(root).unwrap_or(&dir).display()
                ))
            }
            Ok(m) if !m.file_type().is_symlink() && !m.is_dir() => {
                return Err(format!("{} is not a directory", dir.display()))
            }
            Ok(_) => {}
            Err(_) => break, // does not exist yet; Roy will create it
        }
    }
    Ok(())
}

fn temp_sibling(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    path.with_file_name(format!(".{name}.roy-tmp-{}-{nanos}", std::process::id()))
}

/// Writes via a temporary sibling and rename, so readers never see a partial file.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    atomic_write_with_permissions(path, bytes, None)
}

pub fn atomic_write_with_permissions(
    path: &Path,
    bytes: &[u8],
    permissions: Option<fs::Permissions>,
) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = temp_sibling(path);
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        if let Some(permissions) = permissions {
            f.set_permissions(permissions)?;
        }
        f.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Removes empty directories from `start` upwards, stopping at `stop` or any
/// non-empty directory. `stop` itself is never removed.
pub fn prune_empty_dirs(start: &Path, stop: &Path) {
    let mut dir = start.to_path_buf();
    while dir.starts_with(stop) && dir != stop {
        if fs::remove_dir(&dir).is_err() {
            break; // not empty, or not ours to remove
        }
        match dir.parent() {
            Some(p) => dir = p.to_path_buf(),
            None => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_creates_parents_and_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a/b/c.txt");
        atomic_write(&p, b"one").unwrap();
        atomic_write(&p, b"two").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"two");
        assert_eq!(fs::read_dir(p.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn prune_stops_at_boundary_and_non_empty_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let stop = dir.path().join(".claude/skills");
        fs::create_dir_all(stop.join("x/scripts")).unwrap();
        fs::write(stop.join("keep.txt"), "").unwrap();
        prune_empty_dirs(&stop.join("x/scripts"), &stop);
        assert!(!stop.join("x").exists());
        assert!(stop.exists());
    }

    #[test]
    fn destinations_must_stay_inside_containers_without_symlinks() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let c = [".claude/skills"];
        assert!(check_destination(root, ".claude/skills/x/SKILL.md", &c, false).is_ok());
        assert!(check_destination(root, ".claude/skills/../../etc/x", &c, false).is_err());
        assert!(check_destination(root, "/etc/x", &c, false).is_err());
        assert!(check_destination(root, ".claude/rules/x.md", &c, false).is_err());
        let outside = tempfile::tempdir().unwrap();
        fs::create_dir(root.join(".claude")).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.join(".claude/skills")).unwrap();
        assert!(
            check_destination(root, ".claude/skills/x/SKILL.md", &c, false)
                .unwrap_err()
                .contains("symlink")
        );
        assert!(check_destination(root, ".claude/skills/x/SKILL.md", &c, true).is_ok());
    }

    #[test]
    fn sha256_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
