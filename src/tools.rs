//! Tool detection and adapters that map canonical content to tool-native files.
//!
//! Verified mappings (see `adapters/<tool>/README.md` for sources):
//!
//! | content  | Claude Code                 | Cursor                       | Codex                         |
//! |----------|-----------------------------|------------------------------|-------------------------------|
//! | skill    | .claude/skills/<n>/SKILL.md | .cursor/skills/<n>/SKILL.md  | .agents/skills/<n>/SKILL.md   |
//! | rule     | .claude/rules/<n>.md        | .cursor/rules/<n>.mdc        | unsupported                   |
//! | workflow | skill, user-invoked only    | skill, user-invoked only     | skill (fallback)              |
//!
//! Global scope uses the same relative paths under the home directory, except
//! Cursor rules, which are configured in Cursor settings and are unsupported.

use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::content::{Component, Kind};

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    clap::ValueEnum,
)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    Claude,
    Cursor,
    Codex,
}

pub const ALL_TOOLS: [Tool; 3] = [Tool::Claude, Tool::Cursor, Tool::Codex];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    Project,
    Global,
}

impl fmt::Display for Scope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Scope::Project => "project",
            Scope::Global => "global",
        })
    }
}

impl fmt::Display for Tool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Tool::Claude => "claude",
            Tool::Cursor => "cursor",
            Tool::Codex => "codex",
        })
    }
}

impl Tool {
    /// Paths (relative to the scope root) whose presence indicates the tool is in use.
    pub fn markers(self, scope: Scope) -> &'static [&'static str] {
        match (self, scope) {
            (Tool::Claude, Scope::Project) => &[".claude", "CLAUDE.md", "CLAUDE.local.md"],
            (Tool::Cursor, Scope::Project) => &[".cursor", ".cursorrules"],
            (Tool::Codex, Scope::Project) => &[".codex", ".agents"],
            (Tool::Claude, Scope::Global) => &[".claude"],
            (Tool::Cursor, Scope::Global) => &[".cursor"],
            (Tool::Codex, Scope::Global) => &[".codex", ".agents"],
        }
    }

    pub fn detected(self, scope: Scope, root: &Path) -> bool {
        self.markers(scope)
            .iter()
            .any(|m| root.join(m).symlink_metadata().is_ok())
    }

    /// Directories Roy installs into and must never delete, even when empty.
    pub fn containers(self) -> &'static [&'static str] {
        match self {
            Tool::Claude => &[".claude/skills", ".claude/rules"],
            Tool::Cursor => &[".cursor/skills", ".cursor/rules"],
            Tool::Codex => &[".agents/skills"],
        }
    }

    fn skills_dir(self) -> &'static str {
        match self {
            Tool::Claude => ".claude/skills",
            Tool::Cursor => ".cursor/skills",
            Tool::Codex => ".agents/skills",
        }
    }
}

pub fn detect(scope: Scope, root: &Path) -> Vec<Tool> {
    ALL_TOOLS
        .into_iter()
        .filter(|t| t.detected(scope, root))
        .collect()
}

/// A file an adapter wants to place, relative to the scope root.
#[derive(Debug, Clone)]
pub struct Rendered {
    pub path: String,
    pub bytes: Vec<u8>,
}

/// Renders a component for a tool, or explains why it is unsupported.
pub fn render(component: &Component, tool: Tool, scope: Scope) -> Result<Vec<Rendered>, String> {
    if let Some(allowed) = &component.tools {
        if !allowed.contains(&tool) {
            return Err(format!(
                "component is not offered for {tool} (roy.toml tools)"
            ));
        }
    }
    match (component.kind, tool) {
        (Kind::Skill, _) => Ok(render_skill(component, tool, false)),
        (Kind::Workflow, Tool::Claude | Tool::Cursor) => Ok(render_skill(component, tool, true)),
        // Codex has no user-only invocation flag in SKILL.md; the skill can
        // still be invoked explicitly with `$name`.
        (Kind::Workflow, Tool::Codex) => Ok(render_skill(component, tool, false)),
        (Kind::Rule, Tool::Claude) => Ok(vec![Rendered {
            path: format!(".claude/rules/{}.md", component.name),
            bytes: claude_rule(component).into_bytes(),
        }]),
        (Kind::Rule, Tool::Cursor) if scope == Scope::Global => Err(
            "Cursor user rules are configured in Cursor Settings, not files; install per project instead"
                .into(),
        ),
        (Kind::Rule, Tool::Cursor) => Ok(vec![Rendered {
            path: format!(".cursor/rules/{}.mdc", component.name),
            bytes: cursor_rule(component).into_bytes(),
        }]),
        (Kind::Rule, Tool::Codex) => Err(
            "Codex has no native Markdown rule files (.codex/rules are command policies); use roy codex-rules to preview an AGENTS.md block"
                .into(),
        ),
    }
}

fn render_skill(component: &Component, tool: Tool, user_invoked_only: bool) -> Vec<Rendered> {
    let dir = format!("{}/{}", tool.skills_dir(), component.name);
    let mut fm = format!(
        "---\nname: {}\ndescription: {}\n",
        component.name,
        yaml_string(&component.description)
    );
    if user_invoked_only {
        fm.push_str("disable-model-invocation: true\n");
    }
    fm.push_str("---\n\n");
    let mut out = vec![Rendered {
        path: format!("{dir}/SKILL.md"),
        bytes: format!("{fm}{}", component.body).into_bytes(),
    }];
    for (rel, bytes) in &component.resources {
        out.push(Rendered {
            path: format!("{dir}/{rel}"),
            bytes: bytes.clone(),
        });
    }
    out
}

fn claude_rule(component: &Component) -> String {
    if component.globs.is_empty() {
        return component.body.clone();
    }
    let mut fm = String::from("---\npaths:\n");
    for g in &component.globs {
        fm.push_str(&format!("  - {}\n", yaml_string(g)));
    }
    fm.push_str("---\n\n");
    format!("{fm}{}", component.body)
}

fn cursor_rule(component: &Component) -> String {
    // Cursor expects comma-separated, unquoted globs.
    let always = component.globs.is_empty();
    format!(
        "---\ndescription: {}\nglobs: {}\nalwaysApply: {always}\n---\n\n{}",
        yaml_string(&component.description),
        component.globs.join(","),
        component.body
    )
}

fn yaml_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn component(kind: Kind, globs: &[&str]) -> Component {
        Component {
            id: "cat/x".into(),
            category: "cat".into(),
            kind,
            name: "cat-x".into(),
            version: "1.0.0".into(),
            description: "Say \"hi\"".into(),
            globs: globs.iter().map(|g| g.to_string()).collect(),
            tools: None,
            body: "# Body\n".into(),
            resources: vec![("scripts/a.sh".into(), b"echo".to_vec())],
        }
    }

    #[test]
    fn detects_tools_from_markers() {
        let dir = tempfile::tempdir().unwrap();
        assert!(detect(Scope::Project, dir.path()).is_empty());
        std::fs::create_dir(dir.path().join(".claude")).unwrap();
        std::fs::write(dir.path().join(".cursorrules"), "").unwrap();
        assert_eq!(
            detect(Scope::Project, dir.path()),
            vec![Tool::Claude, Tool::Cursor]
        );
        std::fs::write(dir.path().join("AGENTS.md"), "").unwrap();
        assert!(!Tool::Codex.detected(Scope::Project, dir.path()));
        std::fs::create_dir(dir.path().join(".codex")).unwrap();
        assert!(Tool::Codex.detected(Scope::Project, dir.path()));
    }

    #[test]
    fn renders_skills_per_tool() {
        let c = component(Kind::Skill, &[]);
        let claude = render(&c, Tool::Claude, Scope::Project).unwrap();
        assert_eq!(claude[0].path, ".claude/skills/cat-x/SKILL.md");
        assert_eq!(claude[1].path, ".claude/skills/cat-x/scripts/a.sh");
        let text = String::from_utf8(claude[0].bytes.clone()).unwrap();
        assert!(
            text.starts_with("---\nname: cat-x\ndescription: \"Say \\\"hi\\\"\"\n---\n\n# Body")
        );
        assert_eq!(
            render(&c, Tool::Cursor, Scope::Project).unwrap()[0].path,
            ".cursor/skills/cat-x/SKILL.md"
        );
        assert_eq!(
            render(&c, Tool::Codex, Scope::Global).unwrap()[0].path,
            ".agents/skills/cat-x/SKILL.md"
        );
    }

    #[test]
    fn renders_workflows_as_user_invoked_skills() {
        let c = component(Kind::Workflow, &[]);
        let text =
            |t| String::from_utf8(render(&c, t, Scope::Project).unwrap()[0].bytes.clone()).unwrap();
        assert!(text(Tool::Claude).contains("disable-model-invocation: true"));
        assert!(text(Tool::Cursor).contains("disable-model-invocation: true"));
        assert!(!text(Tool::Codex).contains("disable-model-invocation"));
    }

    #[test]
    fn renders_rules_and_reports_unsupported() {
        let scoped = component(Kind::Rule, &["**/*.kt", "**/*.kts"]);
        let claude = String::from_utf8(
            render(&scoped, Tool::Claude, Scope::Project).unwrap()[0]
                .bytes
                .clone(),
        )
        .unwrap();
        assert!(claude.starts_with("---\npaths:\n  - \"**/*.kt\"\n  - \"**/*.kts\"\n---\n"));
        let cursor = render(&scoped, Tool::Cursor, Scope::Project).unwrap();
        assert_eq!(cursor[0].path, ".cursor/rules/cat-x.mdc");
        let cursor = String::from_utf8(cursor[0].bytes.clone()).unwrap();
        assert!(cursor.contains("globs: **/*.kt,**/*.kts\nalwaysApply: false\n"));

        let always = component(Kind::Rule, &[]);
        let claude = String::from_utf8(
            render(&always, Tool::Claude, Scope::Project).unwrap()[0]
                .bytes
                .clone(),
        )
        .unwrap();
        assert_eq!(claude, "# Body\n");
        assert!(String::from_utf8(
            render(&always, Tool::Cursor, Scope::Project).unwrap()[0]
                .bytes
                .clone()
        )
        .unwrap()
        .contains("alwaysApply: true"));

        assert!(render(&always, Tool::Codex, Scope::Project).is_err());
        assert!(render(&always, Tool::Cursor, Scope::Global).is_err());
        let mut limited = component(Kind::Skill, &[]);
        limited.tools = Some(vec![Tool::Claude]);
        assert!(render(&limited, Tool::Cursor, Scope::Project).is_err());
    }
}
