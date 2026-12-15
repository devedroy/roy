# Roy repository agent instructions

This repository builds Roy, a Rust CLI that distributes reusable AI skills, rules and workflows. Read `docs/DECISIONS.md` before proposing changes.

## Boundaries
- `content/` is the canonical **distributable** library. `.claude/`, `.cursor/`, and root `AGENTS.md`/`CLAUDE.md` are **development-time** instructions for agents working on Roy; never package them as user content.
- Discover actual code paths and existing patterns before editing. Do not invent architecture, files, commands or supported adapter behavior.
- Keep changes minimal and scoped. For investigation or plan-only requests, do not modify files until approved.
- Never silently overwrite or remove unmanaged files. Preserve user changes and explicit tool choices.
- A local project `.roy/` directory must not be required for target repositories. Track managed installs in a user registry.
- No Cargo requirement for end users. Releases use precompiled binaries and a verified `install.sh`.
- The MVP CLI is implemented in `src/`; verify behavior with tests before claiming new behavior works.

## Adding Roy content
1. Identify category and component under `content/<category>/` (e.g. `content/android/skills/<name>/SKILL.md`).
2. Reuse established naming/frontmatter patterns; write actionable, tool-neutral content where possible.
3. Keep tool-specific mapping in `adapters/`, not canonical content.
4. Every component needs a `roy.toml` manifest and a body file without frontmatter (see README "Adding content"); bump `version` when content changes. Run `cargo test` to validate the library.
5. Validate that packaged releases exclude repository-development instructions.

## Engineering workflow
- Rust: small modules, explicit errors, safe filesystem operations, deterministic tests; run `cargo fmt --check`, `cargo clippy`, `cargo test` when available.
- For file mutations: design dry-run, ownership checks, checksums, atomic writes and conflict behavior first.
- Explain changed files, tests run, and any unimplemented pieces.
