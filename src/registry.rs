//! Machine-local registry of Roy installations, kept outside target repositories.
//!
//! Location: `$ROY_CONFIG_DIR`, else `$XDG_CONFIG_HOME/roy`, else `~/.config/roy`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::fsutil::atomic_write;
use crate::tools::{Scope, Tool};

const REGISTRY_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolMode {
    /// Tools were auto-detected; newly detected tools are synchronized.
    Auto,
    /// Tools were chosen with `--tool`; never expanded automatically.
    Explicit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Selection {
    /// `category` or `category/component`.
    pub item: String,
    pub mode: ToolMode,
    pub tools: Vec<Tool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ManagedFile {
    /// Path relative to the installation root, `/`-separated.
    pub path: String,
    pub tool: Tool,
    pub component: String,
    pub version: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Installation {
    pub scope: Scope,
    pub root: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    pub selections: Vec<Selection>,
    pub files: Vec<ManagedFile>,
    /// Tools whose configuration directory Roy itself created via `--tool`.
    /// Their presence must not count as "newly detected" for auto selections.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub created_tools: Vec<Tool>,
    pub updated_at: u64,
}

impl Installation {
    pub fn file(&self, path: &str) -> Option<&ManagedFile> {
        self.files.iter().find(|f| f.path == path)
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Registry {
    pub version: u32,
    pub installations: Vec<Installation>,
}

pub fn config_dir() -> Result<PathBuf, String> {
    if let Some(d) = std::env::var_os("ROY_CONFIG_DIR") {
        return Ok(PathBuf::from(d));
    }
    if let Some(d) = std::env::var_os("XDG_CONFIG_HOME").filter(|d| !d.is_empty()) {
        return Ok(PathBuf::from(d).join("roy"));
    }
    Ok(crate::home_dir()?.join(".config/roy"))
}

pub fn registry_path() -> Result<PathBuf, String> {
    Ok(config_dir()?.join("registry.json"))
}

impl Registry {
    pub fn load() -> Result<Registry, String> {
        let path = registry_path()?;
        match fs::read(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Registry {
                version: REGISTRY_VERSION,
                installations: Vec::new(),
            }),
            Err(e) => Err(format!("reading {}: {e}", path.display())),
            Ok(bytes) => {
                let reg: Registry = serde_json::from_slice(&bytes).map_err(|e| {
                    format!(
                        "registry {} is corrupt ({e}). Roy will not overwrite it; move it aside and run `roy adopt` to re-register content.",
                        path.display()
                    )
                })?;
                if reg.version > REGISTRY_VERSION {
                    return Err(format!(
                        "registry {} was written by a newer Roy (format {}); run `roy upgrade`",
                        path.display(),
                        reg.version
                    ));
                }
                Ok(reg)
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = registry_path()?;
        let mut json = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        json.push(b'\n');
        atomic_write(&path, &json).map_err(|e| format!("writing {}: {e}", path.display()))
    }

    pub fn find(&self, scope: Scope, root: &Path) -> Option<usize> {
        self.installations
            .iter()
            .position(|i| i.scope == scope && i.root == root)
    }

    pub fn get_or_insert(&mut self, scope: Scope, root: &Path) -> usize {
        if let Some(i) = self.find(scope, root) {
            return i;
        }
        self.installations.push(Installation {
            scope,
            root: root.to_path_buf(),
            remote: None,
            selections: Vec::new(),
            files: Vec::new(),
            created_tools: Vec::new(),
            updated_at: now(),
        });
        self.installations.len() - 1
    }

    /// Drops installations that no longer own anything.
    pub fn prune_empty(&mut self) {
        self.installations
            .retain(|i| !i.selections.is_empty() || !i.files.is_empty());
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Exclusive lock on the registry for the duration of a mutating command.
///
/// Uses an OS advisory lock, which the kernel releases if the process dies,
/// so an interrupted run never leaves a stale lock behind.
pub struct Lock {
    _file: fs::File,
}

impl Lock {
    /// Returns `None` for dry runs, which must not create any state.
    pub fn acquire(dry_run: bool) -> Result<Option<Lock>, String> {
        if dry_run {
            return Ok(None);
        }
        let dir = config_dir()?;
        fs::create_dir_all(&dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
        let path = dir.join("registry.lock");
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|e| format!("opening lock {}: {e}", path.display()))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Lock { _file: file })),
            Err(fs::TryLockError::WouldBlock) => Err(format!(
                "another roy process is running (lock held on {}); wait for it to finish",
                path.display()
            )),
            Err(fs::TryLockError::Error(e)) => Err(format!("locking {}: {e}", path.display())),
        }
    }
}
