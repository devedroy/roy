# Tool adapters

Adapters map canonical `content/` components to tool-native files. The mapping
is implemented in `src/tools.rs`; these documents record what each mapping is
based on and what is deliberately unsupported. Paths are relative to the
repository root (project scope) or the home directory (`--global`).

| content  | Claude Code                          | Cursor                               | Codex                              |
|----------|--------------------------------------|--------------------------------------|------------------------------------|
| skill    | `.claude/skills/<name>/SKILL.md`     | `.cursor/skills/<name>/SKILL.md`     | `.agents/skills/<name>/SKILL.md`   |
| rule     | `.claude/rules/<name>.md`            | `.cursor/rules/<name>.mdc` (project only) | opt-in `AGENTS.md` block; skipped by normal installs |
| workflow | skill with `disable-model-invocation: true` | skill with `disable-model-invocation: true` | skill (fallback)        |

Formats were verified against official documentation on 2026-12-15. Tool
behavior changes over time; re-verify before changing a mapping.
