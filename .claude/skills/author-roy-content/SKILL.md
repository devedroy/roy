---
name: author-roy-content
description: Add or revise reusable skills, rules, and workflows in Roy's distributable content library.
---

# Author Roy content

1. Read `AGENTS.md` and `docs/DECISIONS.md`.
2. Inspect existing content in the requested category before creating files.
3. Ask only if category, intended behavior or safety boundary cannot be reasonably determined.
4. Place reusable content under `content/<category>/`; do not confuse this skill with the content being distributed.
5. Make instructions concise, testable, and compatible with canonical content conventions.
6. Check adapter implications for Claude, Cursor and Codex; do not assume parity.
7. Each component is a directory with `roy.toml` and `SKILL.md`/`RULE.md`/`WORKFLOW.md` (no frontmatter); see README "Adding content". Run `cargo test`.
8. Report new files and any adapter or manifest follow-up required.
