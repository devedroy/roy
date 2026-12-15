# Cursor adapter

Detection (project): `.cursor/` or legacy `.cursorrules`. Global: `~/.cursor/`.

| content  | destination | format |
|----------|-------------|--------|
| skill    | `.cursor/skills/<name>/SKILL.md` (+ resources) | frontmatter `name` (must match folder), `description` |
| rule     | `.cursor/rules/<name>.mdc` | frontmatter `description`, `globs` (comma-separated, unquoted), `alwaysApply` (`true` when the rule has no globs) |
| workflow | `.cursor/skills/<name>/SKILL.md` | skill frontmatter plus `disable-model-invocation: true` |

Unsupported
- **Global rules**: Cursor user rules live in Cursor Settings, not files; `roy add --global`
  reports Cursor rules as unsupported. Install rules per project instead.

Notes
- Cursor's own docs migrate commands to skills with `disable-model-invocation: true`,
  so workflows use that form instead of `.cursor/commands/`.
- Cursor also reads `.claude/skills/` and `.agents/skills/` for compatibility. When
  several tools are installed, Cursor may list a skill from more than one location.

Sources: Cursor documentation (now served at https://docs.grok.com/build/…):
agents-window/rules, agents-window/help/customization/skills.
