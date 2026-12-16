//! `roy upgrade`: replace the running binary with a verified GitHub Release build.
//!
//! Release layout (produced by `.github/workflows/release.yml`):
//!   roy-<tag>-<target>.tar.gz  containing  roy-<tag>-<target>/roy
//!   SHA256SUMS                 lines of `<sha256>  <file name>`
//!
//! Downloads use `curl` (or `wget`), which `install.sh` also requires.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::fsutil::sha256_hex;
use crate::ui;

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// Release target triple for the running platform.
pub fn target() -> Result<&'static str, String> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("macos", "x86_64") => Ok("x86_64-apple-darwin"),
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-musl"),
        ("linux", "aarch64") => Ok("aarch64-unknown-linux-musl"),
        (os, arch) => Err(format!("no Roy release is published for {os}/{arch}")),
    }
}

pub fn repo() -> Result<String, String> {
    if let Ok(r) = std::env::var("ROY_REPO") {
        if !r.is_empty() {
            return Ok(r);
        }
    }
    option_env!("ROY_REPO")
        .filter(|r| !r.is_empty())
        .map(str::to_string)
        .ok_or_else(|| {
            "this Roy build does not know its release repository; set ROY_REPO=<owner>/roy"
                .to_string()
        })
}

/// Parses `v1.2.3` / `1.2.3` (pre-release suffixes are ignored for ordering).
pub fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.trim().trim_start_matches('v');
    let core = v.split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u64>().ok());
    let parsed = (it.next()??, it.next()??, it.next()??);
    it.next().is_none().then_some(parsed)
}

fn fetch(url: &str, dest: &Path) -> Result<(), String> {
    let curl = Command::new("curl")
        .args(["-fsSL", "--retry", "2", "-o"])
        .arg(dest)
        .arg(url)
        .status();
    match curl {
        Ok(s) if s.success() => return Ok(()),
        Ok(s) => return Err(format!("download failed ({s}): {url}")),
        Err(_) => {}
    }
    let wget = Command::new("wget")
        .args(["-q", "-O"])
        .arg(dest)
        .arg(url)
        .status();
    match wget {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("download failed ({s}): {url}")),
        Err(_) => Err("neither curl nor wget is available".into()),
    }
}

fn latest_tag(repo: &str, tmp: &Path) -> Result<String, String> {
    let api = std::env::var("ROY_RELEASE_API_URL")
        .unwrap_or_else(|_| format!("https://api.github.com/repos/{repo}/releases/latest"));
    let file = tmp.join("latest.json");
    fetch(&api, &file)?;
    let json: serde_json::Value =
        serde_json::from_slice(&fs::read(&file).map_err(|e| e.to_string())?)
            .map_err(|e| format!("unexpected response from {api}: {e}"))?;
    json["tag_name"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("no tag_name in response from {api}"))
}

pub fn checksum_for<'a>(sums: &'a str, file: &str) -> Option<&'a str> {
    sums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        (name == file && hash.len() == 64).then_some(hash)
    })
}

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Creates a fresh directory only this user can access, so downloaded and
/// verified files cannot be swapped by other local users before use.
fn private_temp_dir() -> Result<TempDir, String> {
    use std::os::unix::fs::DirBuilderExt;
    let base = std::env::temp_dir();
    for attempt in 0..16u32 {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = base.join(format!(
            "roy-upgrade-{}-{nanos}-{attempt}",
            std::process::id()
        ));
        match fs::DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => return Ok(TempDir(dir)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(format!(
                    "creating temporary directory in {}: {e}",
                    base.display()
                ))
            }
        }
    }
    Err("could not create a private temporary directory".into())
}

pub fn run(to: Option<&str>, dry_run: bool) -> Result<i32, String> {
    let repo = repo()?;
    let target = target()?;
    let tmp = private_temp_dir()?;

    let tag = match to {
        Some(t) => {
            if t.starts_with('v') {
                t.to_string()
            } else {
                format!("v{t}")
            }
        }
        None => {
            let step = ui::step("Checking latest release");
            let tag = latest_tag(&repo, &tmp.0)?;
            step.done();
            tag
        }
    };
    if !crate::content::is_version(&tag[1..]) {
        return Err(format!(
            "invalid release version '{tag}' (expected vMAJOR.MINOR.PATCH)"
        ));
    }
    let current = parse_version(CURRENT).unwrap();
    let wanted = parse_version(&tag).unwrap();
    println!(
        "roy {CURRENT} installed; {} release: {tag}",
        if to.is_some() { "requested" } else { "latest" }
    );
    if to.is_none() && wanted <= current {
        println!("Already up to date.");
        return Ok(0);
    }

    let exe = std::env::current_exe()
        .and_then(|p| p.canonicalize())
        .map_err(|e| format!("cannot locate the running roy binary: {e}"))?;
    let asset = format!("roy-{tag}-{target}.tar.gz");
    let base = std::env::var("ROY_RELEASE_BASE_URL")
        .unwrap_or_else(|_| format!("https://github.com/{repo}/releases/download/{tag}"));
    if dry_run {
        println!(
            "[dry run] would download {base}/{asset}, verify it against SHA256SUMS and replace {}",
            exe.display()
        );
        return Ok(0);
    }

    let archive = tmp.0.join(&asset);
    let sums_path = tmp.0.join("SHA256SUMS");
    let step = ui::step("Downloading release");
    fetch(&format!("{base}/SHA256SUMS"), &sums_path)?;
    fetch(&format!("{base}/{asset}"), &archive)?;
    step.done();
    let step = ui::step("Verifying checksum");
    let sums = fs::read_to_string(&sums_path).map_err(|e| e.to_string())?;
    let expected = checksum_for(&sums, &asset)
        .ok_or_else(|| format!("SHA256SUMS has no entry for {asset}"))?;
    let actual = sha256_hex(&fs::read(&archive).map_err(|e| e.to_string())?);
    if actual != expected {
        return Err(format!(
            "checksum mismatch for {asset} (expected {expected}, got {actual}); nothing was changed"
        ));
    }
    step.done();
    println!("verified {asset} (sha256 {actual})");

    let step = ui::step("Installing new binary");
    let unpack = tmp.0.join("unpack");
    fs::create_dir_all(&unpack).map_err(|e| e.to_string())?;
    let status = Command::new("tar")
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(&unpack)
        .status()
        .map_err(|e| format!("running tar: {e}"))?;
    if !status.success() {
        return Err("failed to extract release archive; nothing was changed".into());
    }
    let new_bin = unpack.join(format!("roy-{tag}-{target}")).join("roy");
    if !new_bin.is_file() {
        return Err(format!(
            "archive does not contain roy-{tag}-{target}/roy; nothing was changed"
        ));
    }

    // Stage next to the current binary so the final rename is atomic.
    let dir = exe.parent().ok_or("binary has no parent directory")?;
    let staged = dir.join(format!(".roy-upgrade-{}", std::process::id()));
    fs::copy(&new_bin, &staged).map_err(|e| {
        format!(
            "cannot write to {} ({e}). Re-run install.sh, or upgrade with permissions for that directory.",
            dir.display()
        )
    })?;
    let cleanup = |e: String| {
        let _ = fs::remove_file(&staged);
        e
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&staged, fs::Permissions::from_mode(0o755))
            .map_err(|e| cleanup(e.to_string()))?;
    }
    let out = Command::new(&staged)
        .arg("--version")
        .output()
        .map_err(|e| {
            cleanup(format!(
                "new binary failed to run: {e}; nothing was changed"
            ))
        })?;
    let reported = String::from_utf8_lossy(&out.stdout);
    if !out.status.success()
        || parse_version(reported.split_whitespace().last().unwrap_or("")) != Some(wanted)
    {
        return Err(cleanup(format!(
            "new binary reported '{}' instead of {tag}; nothing was changed",
            reported.trim()
        )));
    }
    fs::rename(&staged, &exe).map_err(|e| {
        cleanup(format!(
            "replacing {}: {e}; nothing was changed",
            exe.display()
        ))
    })?;
    step.done();
    println!("Upgraded roy {CURRENT} -> {tag} at {}", exe.display());
    println!("Run `roy update --all` to apply new content to your installations.");
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_orders_versions() {
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("0.10.0-rc.1"), Some((0, 10, 0)));
        assert_eq!(parse_version("1.2"), None);
        assert!(parse_version("v0.10.0") > parse_version("v0.9.9"));
    }

    #[test]
    fn finds_checksums() {
        let sums = format!(
            "{}  roy-v1.0.0-x86_64-apple-darwin.tar.gz\n{}  other\n",
            "a".repeat(64),
            "b".repeat(64)
        );
        assert_eq!(
            checksum_for(&sums, "roy-v1.0.0-x86_64-apple-darwin.tar.gz"),
            Some("a".repeat(64).as_str())
        );
        assert_eq!(checksum_for(&sums, "missing"), None);
    }

    #[test]
    fn current_platform_has_a_target() {
        if cfg!(any(target_os = "macos", target_os = "linux")) {
            assert!(target().is_ok());
        }
    }
}
