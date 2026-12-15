//! Canonical content library: discovery and validation of manifests.
//!
//! Layout (no category or component names are hardcoded):
//!
//! ```text
//! content/<category>/category.toml
//! content/<category>/<any dirs>/<component>/roy.toml
//! content/<category>/<any dirs>/<component>/SKILL.md | RULE.md | WORKFLOW.md (+ skill resources)
//! ```

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::Deserialize;

use crate::tools::Tool;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/embedded_content.rs"));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Skill,
    Rule,
    Workflow,
}

impl Kind {
    pub fn entry_file(self) -> &'static str {
        match self {
            Kind::Skill => "SKILL.md",
            Kind::Rule => "RULE.md",
            Kind::Workflow => "WORKFLOW.md",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Kind::Skill => "skill",
            Kind::Rule => "rule",
            Kind::Workflow => "workflow",
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ComponentManifest {
    id: String,
    category: String,
    #[serde(rename = "type")]
    kind: Kind,
    name: String,
    version: String,
    description: String,
    #[serde(default)]
    globs: Vec<String>,
    tools: Option<Vec<Tool>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CategoryManifest {
    description: String,
}

#[derive(Debug, Clone)]
pub struct Component {
    pub id: String,
    pub category: String,
    pub kind: Kind,
    pub name: String,
    pub version: String,
    pub description: String,
    pub globs: Vec<String>,
    /// Optional author allowlist; `None` means every compatible tool.
    pub tools: Option<Vec<Tool>>,
    /// Entry body (no frontmatter).
    pub body: String,
    /// Additional skill resources, relative to the component directory.
    pub resources: Vec<(String, Vec<u8>)>,
}

#[derive(Debug, Clone)]
pub struct Category {
    pub name: String,
    pub description: String,
    pub components: Vec<String>,
}

#[derive(Debug)]
pub struct Library {
    pub categories: BTreeMap<String, Category>,
    pub components: BTreeMap<String, Component>,
    /// Where the library came from, for diagnostics.
    pub source: String,
}

impl Library {
    /// Loads `ROY_CONTENT_DIR` if set, otherwise the content bundled at build time.
    pub fn load() -> Result<Library, String> {
        match std::env::var_os("ROY_CONTENT_DIR") {
            Some(dir) => Library::from_dir(Path::new(&dir)),
            None => Library::embedded(),
        }
    }

    pub fn embedded() -> Result<Library, String> {
        let files = embedded::FILES
            .iter()
            .map(|(p, b)| (p.to_string(), b.to_vec()))
            .collect();
        Library::from_files(files, "bundled".into())
    }

    pub fn from_dir(dir: &Path) -> Result<Library, String> {
        let mut files = Vec::new();
        read_tree(dir, dir, &mut files)
            .map_err(|e| format!("reading content directory {}: {e}", dir.display()))?;
        Library::from_files(files, dir.display().to_string())
    }

    pub fn from_files(files: Vec<(String, Vec<u8>)>, source: String) -> Result<Library, String> {
        let mut categories = BTreeMap::new();
        let mut component_dirs = Vec::new();
        for (path, _) in &files {
            validate_path(path)?;
        }
        for (path, bytes) in &files {
            let parts: Vec<&str> = path.split('/').collect();
            if parts.len() == 2 && parts[1] == "category.toml" {
                let m: CategoryManifest = parse_toml(path, bytes)?;
                validate_slug(parts[0], path)?;
                categories.insert(
                    parts[0].to_string(),
                    Category {
                        name: parts[0].to_string(),
                        description: m.description,
                        components: Vec::new(),
                    },
                );
            } else if parts.len() >= 3 && parts[parts.len() - 1] == "roy.toml" {
                component_dirs.push(path.trim_end_matches("roy.toml").to_string());
            }
        }

        let mut components = BTreeMap::new();
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        for dir in &component_dirs {
            if let Some(outer) = component_dirs
                .iter()
                .find(|o| *o != dir && dir.starts_with(o.as_str()))
            {
                return Err(format!("{dir}roy.toml is nested inside component {outer}"));
            }
            let manifest_path = format!("{dir}roy.toml");
            let bytes = &files.iter().find(|(p, _)| *p == manifest_path).unwrap().1;
            let m: ComponentManifest = parse_toml(&manifest_path, bytes)?;
            let component = build_component(dir, m, &files)?;
            if !categories.contains_key(&component.category) {
                return Err(format!(
                    "{manifest_path}: category '{}' has no {}/category.toml",
                    component.category, component.category
                ));
            }
            if let Some(other) = names.insert(component.name.clone(), component.id.clone()) {
                return Err(format!(
                    "{manifest_path}: name '{}' is already used by {other}",
                    component.name
                ));
            }
            if components.contains_key(&component.id) {
                return Err(format!("{manifest_path}: duplicate id '{}'", component.id));
            }
            components.insert(component.id.clone(), component);
        }

        // Files outside any component or category manifest are almost always mistakes.
        for (path, _) in &files {
            let is_category = path.split('/').count() == 2 && path.ends_with("/category.toml");
            if !is_category && !component_dirs.iter().any(|d| path.starts_with(d.as_str())) {
                return Err(format!(
                    "{path}: file is not part of any component (missing roy.toml?)"
                ));
            }
        }

        for c in components.values() {
            categories
                .get_mut(&c.category)
                .unwrap()
                .components
                .push(c.id.clone());
        }
        Ok(Library {
            categories,
            components,
            source,
        })
    }

    /// Expands a selection item (`category` or `category/component`) into component ids.
    pub fn resolve_item(&self, item: &str) -> Result<Vec<String>, String> {
        if let Some(cat) = self.categories.get(item) {
            return Ok(cat.components.clone());
        }
        if self.components.contains_key(item) {
            return Ok(vec![item.to_string()]);
        }
        let available: Vec<&str> = self.categories.keys().map(String::as_str).collect();
        Err(format!(
            "unknown category or component '{item}'. Available categories: {}. Run `roy list` for components.",
            available.join(", ")
        ))
    }
}

fn read_tree(dir: &Path, root: &Path, out: &mut Vec<(String, Vec<u8>)>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for path in entries {
        if path.file_name().unwrap().to_string_lossy().starts_with('.') {
            continue;
        }
        if path.is_dir() {
            read_tree(&path, root, out)?;
        } else {
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            out.push((rel, std::fs::read(&path)?));
        }
    }
    Ok(())
}

fn parse_toml<T: serde::de::DeserializeOwned>(path: &str, bytes: &[u8]) -> Result<T, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{path}: not valid UTF-8"))?;
    toml::from_str(text).map_err(|e| format!("{path}: {e}"))
}

/// Content paths become destination paths, so only plain relative segments are allowed.
fn validate_path(path: &str) -> Result<(), String> {
    let ok = !path.starts_with('/')
        && !path.contains('\\')
        && path.split('/').all(|seg| {
            !seg.is_empty() && seg != "." && seg != ".." && !seg.chars().any(char::is_control)
        });
    if ok {
        Ok(())
    } else {
        Err(format!(
            "{path:?}: content paths must be relative, `/`-separated, without `..`, `.` or backslashes"
        ))
    }
}

pub fn validate_slug(s: &str, ctx: &str) -> Result<(), String> {
    let ok = !s.is_empty()
        && s.len() <= 64
        && s.split('-').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        });
    if ok {
        Ok(())
    } else {
        Err(format!(
            "{ctx}: '{s}' must be lowercase letters, digits and single hyphens (max 64 chars)"
        ))
    }
}

fn build_component(
    dir: &str,
    m: ComponentManifest,
    files: &[(String, Vec<u8>)],
) -> Result<Component, String> {
    let ctx = format!("{dir}roy.toml");
    let top = dir.split('/').next().unwrap();
    let leaf = dir.trim_end_matches('/').rsplit('/').next().unwrap();
    if m.category != top {
        return Err(format!(
            "{ctx}: category '{}' must match directory '{top}'",
            m.category
        ));
    }
    let expected_id = format!("{top}/{leaf}");
    if m.id != expected_id {
        return Err(format!(
            "{ctx}: id '{}' must be '{expected_id}' (category/directory)",
            m.id
        ));
    }
    validate_slug(leaf, &ctx)?;
    validate_slug(&m.name, &ctx)?;
    if !is_version(&m.version) {
        return Err(format!(
            "{ctx}: version '{}' must be MAJOR.MINOR.PATCH",
            m.version
        ));
    }
    let description = m.description.trim().to_string();
    if description.is_empty() || description.contains('\n') || description.len() > 1024 {
        return Err(format!(
            "{ctx}: description must be a single non-empty line (max 1024 chars)"
        ));
    }
    if !m.globs.is_empty() && m.kind != Kind::Rule {
        return Err(format!("{ctx}: globs are only supported for rules"));
    }

    let entry = format!("{dir}{}", m.kind.entry_file());
    let mut body = None;
    let mut resources = Vec::new();
    for (path, bytes) in files {
        let Some(rel) = path.strip_prefix(dir) else {
            continue;
        };
        if rel == "roy.toml" {
            continue;
        }
        if *path == entry {
            let text = String::from_utf8(bytes.clone())
                .map_err(|_| format!("{entry}: not valid UTF-8"))?;
            if text.starts_with("---") {
                return Err(format!(
                    "{entry}: remove YAML frontmatter; Roy generates it from roy.toml"
                ));
            }
            body = Some(text);
        } else if m.kind == Kind::Skill {
            resources.push((rel.to_string(), bytes.clone()));
        } else {
            return Err(format!(
                "{path}: {}s may only contain roy.toml and {}",
                m.kind,
                m.kind.entry_file()
            ));
        }
    }
    let body = body.ok_or_else(|| format!("{ctx}: missing {}", m.kind.entry_file()))?;

    Ok(Component {
        id: m.id,
        category: m.category,
        kind: m.kind,
        name: m.name,
        version: m.version,
        description,
        globs: m.globs,
        tools: m.tools,
        body,
        resources,
    })
}

pub fn is_version(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(path: &str, body: &str) -> (String, Vec<u8>) {
        (path.to_string(), body.as_bytes().to_vec())
    }

    fn skill_manifest(id: &str, name: &str) -> String {
        let cat = id.split('/').next().unwrap();
        format!(
            "id = \"{id}\"\ncategory = \"{cat}\"\ntype = \"skill\"\nname = \"{name}\"\nversion = \"1.0.0\"\ndescription = \"d\"\n"
        )
    }

    #[test]
    fn discovers_categories_and_components_from_manifests() {
        let lib = Library::from_files(
            vec![
                f("zeta/category.toml", "description = \"Z\""),
                f(
                    "zeta/skills/one/roy.toml",
                    &skill_manifest("zeta/one", "zeta-one"),
                ),
                f("zeta/skills/one/SKILL.md", "# One"),
                f("zeta/skills/one/scripts/run.sh", "echo"),
            ],
            "test".into(),
        )
        .unwrap();
        assert_eq!(lib.categories["zeta"].components, vec!["zeta/one"]);
        let c = &lib.components["zeta/one"];
        assert_eq!(c.resources[0].0, "scripts/run.sh");
        assert_eq!(lib.resolve_item("zeta").unwrap(), vec!["zeta/one"]);
        assert_eq!(lib.resolve_item("zeta/one").unwrap(), vec!["zeta/one"]);
        assert!(lib.resolve_item("nope").is_err());
    }

    #[test]
    fn rejects_inconsistent_manifests() {
        let base = || {
            vec![
                f("a/category.toml", "description = \"A\""),
                f("a/skills/x/SKILL.md", "# X"),
            ]
        };
        let mut wrong_id = base();
        wrong_id.push(f("a/skills/x/roy.toml", &skill_manifest("a/y", "a-x")));
        assert!(Library::from_files(wrong_id, "t".into())
            .unwrap_err()
            .contains("id"));

        let mut frontmatter = vec![
            f("a/category.toml", "description = \"A\""),
            f("a/skills/x/SKILL.md", "---\nname: x\n---\n"),
        ];
        frontmatter.push(f("a/skills/x/roy.toml", &skill_manifest("a/x", "a-x")));
        assert!(Library::from_files(frontmatter, "t".into())
            .unwrap_err()
            .contains("frontmatter"));

        let mut missing_category = vec![f("b/skills/x/SKILL.md", "# X")];
        missing_category.push(f("b/skills/x/roy.toml", &skill_manifest("b/x", "b-x")));
        assert!(Library::from_files(missing_category, "t".into()).is_err());

        let mut dup = base();
        dup.push(f("a/skills/x/roy.toml", &skill_manifest("a/x", "same")));
        dup.push(f("a/skills/z/roy.toml", &skill_manifest("a/z", "same")));
        dup.push(f("a/skills/z/SKILL.md", "# Z"));
        assert!(Library::from_files(dup, "t".into())
            .unwrap_err()
            .contains("already used"));

        let mut stray = base();
        stray.push(f("a/skills/x/roy.toml", &skill_manifest("a/x", "a-x")));
        stray.push(f("a/notes.md", "loose"));
        assert!(Library::from_files(stray, "t".into())
            .unwrap_err()
            .contains("not part of any component"));
    }

    #[test]
    fn bundled_library_is_valid_and_excludes_dev_config() {
        let lib = Library::embedded().unwrap();
        assert!(!lib.categories.is_empty());
        for (path, _) in embedded::FILES {
            assert!(!path.starts_with(".claude") && !path.starts_with(".cursor"));
            assert!(*path != "AGENTS.md" && *path != "CLAUDE.md");
        }
        // Roy's own development skills must never appear as distributable content.
        for c in lib.components.values() {
            assert_ne!(c.name, "author-roy-content");
            assert_ne!(c.name, "maintain-roy-cli");
        }
    }
}
