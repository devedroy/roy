//! Bundles the distributable `content/` library into the binary.
//!
//! Only `content/` is read. Repository-development configuration
//! (`.claude/`, `.cursor/`, root `AGENTS.md`/`CLAUDE.md`) is never embedded.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

fn collect(dir: &Path, root: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("reading {}: {e}", dir.display()))
        .map(|e| e.expect("dir entry").path())
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy();
        if name.starts_with('.') {
            continue; // .DS_Store, .gitkeep, hidden files
        }
        if path.is_dir() {
            collect(&path, root, out);
        } else {
            out.push(path.strip_prefix(root).unwrap().to_path_buf());
        }
    }
}

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let content = manifest_dir.join("content");
    println!("cargo:rerun-if-changed=content");
    println!("cargo:rerun-if-env-changed=ROY_REPO");

    let mut files = Vec::new();
    collect(&content, &content, &mut files);

    let mut src = String::from("pub static FILES: &[(&str, &[u8])] = &[\n");
    for rel in &files {
        // Unix-only: paths are `/`-separated; the library rejects anything unusual.
        let rel_str = rel.to_string_lossy();
        let abs = content.join(rel);
        println!("cargo:rerun-if-changed={}", abs.display());
        writeln!(
            src,
            "    ({rel_str:?}, include_bytes!({:?})),",
            abs.display().to_string()
        )
        .unwrap();
    }
    src.push_str("];\n");

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("embedded_content.rs");
    fs::write(out, src).unwrap();
}
