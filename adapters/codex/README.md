# Codex adapter

Detection (project): `.codex/` or `.agents/`. Global: `~/.codex/` or `~/.agents/`.
`AGENTS.md` alone is **not** treated as Codex, because Cursor and Claude Code read
it too; use `--tool codex` in that case (`roy doctor` prints a hint).

| content  | destination | format |
|----------|-------------|--------|
| skill    | `.agents/skills/<name>/SKILL.md` (+ resources); global `~/.agents/skills/` | frontmatter `name`, `description` |
| rule     | no native installer destination; opt into `AGENTS.md` with `roy codex-rules` | managed Markdown block |
| workflow | `.agents/skills/<name>/SKILL.md` (fallback) | skill frontmatter; invoke explicitly with `$<name>` |

Unsupported / fallbacks
- **Rules**: Codex natural-language instructions come from `AGENTS.md`, which is a
  user-owned root file that standard Roy installs do not modify. `.codex/rules/*.rules`
  are Starlark command-approval policies, not writing guidance. Preview a separate
  opt-in block with `roy codex-rules common/self-explanatory-code` and add `--apply`
  to write only that block. `--remove` previews removal; add `--apply` to perform it.
  A new Codex session loads the result. An existing `AGENTS.override.md` blocks
  adding or updating the block. Nested guidance still takes precedence. Roy rejects
  a resulting file larger than Codex's default 32 KiB instruction budget, but
  global and nested instruction files and custom configuration also affect that budget.
- **Workflows**: custom prompts (`~/.codex/prompts/`) are global-only and deprecated
  in favor of skills, so workflows are installed as skills. Codex has no SKILL.md
  flag to disable implicit invocation (that lives in optional `agents/openai.yaml`),
  so the workflow may also be selected implicitly by its description.

Sources: https://learn.chatgpt.com/docs/build-skills,
https://learn.chatgpt.com/docs/agent-configuration/agents-md,
https://learn.chatgpt.com/docs/agent-configuration/rules,
https://learn.chatgpt.com/docs/custom-prompts
