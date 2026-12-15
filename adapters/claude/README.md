# Claude Code adapter

Detection (project): `.claude/`, `CLAUDE.md` or `CLAUDE.local.md`. Global: `~/.claude/`.

| content  | destination | format |
|----------|-------------|--------|
| skill    | `.claude/skills/<name>/SKILL.md` (+ resources) | frontmatter `name`, `description` |
| rule     | `.claude/rules/<name>.md` | no frontmatter (always loaded), or `paths:` list when the rule has `globs` |
| workflow | `.claude/skills/<name>/SKILL.md` | skill frontmatter plus `disable-model-invocation: true`, so it runs only when the user types `/<name>` |

Notes
- Custom commands (`.claude/commands/`) still work but Claude Code documents them
  as merged into skills and recommends skills for new work, so workflows are skills.
- Roy never edits `CLAUDE.md`. Rules in `.claude/rules/` load automatically, so no
  import is required.

Sources: https://code.claude.com/docs/en/skills, https://code.claude.com/docs/en/memory
