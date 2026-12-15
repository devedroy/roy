# Developing Roy with AI coding tools

## Two different layers

- **Repository development layer**: root `AGENTS.md`, `CLAUDE.md`, `.claude/skills/`, `.cursor/rules/`. These help agents change Roy itself.
- **Distributable layer**: `content/` and `adapters/`. These are the source material used by Roy to install into *other* repositories.

Do not treat Roy's own development configuration as part of an installable category.

## Example prompts

**Claude Code:** "Use the author-roy-content skill to add an Android Gradle debugging skill. Inspect current content and patterns first. Do not change CLI code."

**Cursor:** "Add an AI repository-exploration workflow to Roy's canonical content. Follow AGENTS.md and existing content structure. Show any adapter implications."

**Codex:** "Read AGENTS.md and docs/DECISIONS.md. Investigate the safest implementation of roy sync. Plan only; do not edit code."

## Instruction loading

`CLAUDE.md` explicitly imports root `AGENTS.md`. Cursor has its own `.cursor/rules/` guidance. Codex can use root `AGENTS.md`. Exact loading behavior depends on tool versions; test in each client. Avoid relying on Markdown links as automatic imports.
