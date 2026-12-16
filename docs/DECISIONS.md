# Roy: agreed decisions

## Identity and distribution
- Repository and CLI name: `roy` (not `.roy`).
- Rust CLI, shell bootstrap. Users do **not** need Rust or Cargo.
- Distribution **only** through precompiled GitHub Releases and `install.sh`; no Cargo or Homebrew installation path in the product plan.
- `roy upgrade` updates the CLI binary; `roy update` updates installed content.
- Release installer should detect OS/architecture, download a pinned/selected GitHub Release artifact, verify checksums, install to a user-writable bin directory and handle PATH guidance. Never silently execute unverified binaries.

## Content model
- GitHub-hosted central source of truth for reusable skills, rules and workflows.
- Independently selectable categories, e.g. `android`, `ios`, `ai`, `common`; allow multiple categories and individual components (`android/debugging`).
- Content is canonical, with adapters for Claude Code, Cursor and Codex. Do not assume identical format or instruction-loading behavior.
- Project profiles may be added, including Android and AI engineering. Keep company-specific material out of public releases.

## Installation and ownership
- Project scope (default) and global scope (`--global` or `--scope global`).
- Managed copy, not symlinks/submodules: write content into existing standard tool locations such as `.claude/` and `.cursor/` without requiring project-local `.roy/`.
- Track selected categories, explicit versus auto-detected tool selection, source version, destinations, checksums and ownership in a per-user registry (proposed `~/.config/roy/`; platform-specific equivalent TBD).
- Never overwrite unmanaged files, silently replace locally modified managed files, or delete unrelated content. Preserve existing `AGENTS.md`, `CLAUDE.md`, tool rules and settings.
- Repeated installs, syncs and updates should be idempotent; use dry-run and safe conflict handling. `roy remove` deletes only verified Roy-owned, unchanged content; modified files require user intervention.
- A registry is machine-local; when another user clones a repository, `roy adopt` can verify released manifests and register recognized content, but must never claim files by name alone.

## Instruction integration
- Existing root `AGENTS.md` remains authoritative for repository-specific guidance. Roy instructions are additive and should not overwrite it.
- Tool-specific adapter handles references/imports when supported; Claude Code can use an explicit import in `CLAUDE.md`. A plain Markdown link does **not** guarantee automatic loading by every agent.
- Proposed precedence: repository-specific instructions > shared Roy instructions > Roy defaults. Tool behavior may vary; conflict policy must be tested.
- With no project `.roy/`, place Roy-owned instruction content in tool-native managed files, and offer a clearly delimited, previewable integration patch for root files where necessary. Do not silently modify root instruction files.

## CLI behavior
- `roy init`: initialize current repository; interactively select content and detected tools, or accept noninteractive selection flags.
- `roy add android ios ai`: install only selected categories; `roy add android/debugging` selects a component. Support `--global` and `--tool claude|cursor|codex`.
- `roy list`: show available and installed content.
- `roy sync`: install already-selected content into newly detected supported tools, additive and idempotent.
- `roy update`: **sync then update** selected content, including newly detected tools when original selection was automatic.
- `roy update --no-sync`: update registered targets only.
- `roy update --tool claude`: restrict action to Claude; never touch Cursor.
- Explicit `--tool claude` selection is sticky: do not automatically expand to Cursor later.
- `roy update --global`: update global content; `roy update --all`: update registered installations.
- `roy upgrade`: update Roy CLI from verified GitHub Release binary.
- `roy remove`, `roy doctor`, `roy adopt`, `--dry-run` supported in design.
- `roy doctor` should report newly detected unsynchronized tools; disappearance of a tool must never cause automatic deletion.
- If a tool supports only part of a category, install compatible components and report skipped ones.

## Open implementation choices (not decisions)
- Exact canonical manifest schema and dependency resolution.
- Tool adapter paths and formats by platform/version; verify against official tool documentation before implementing.
- Windows installer support versus Unix-only `install.sh` and release matrix.
- Registry portability, transactional writes, crash recovery, rollback and locking.
- How `roy init` behaves if no supported tool configuration exists.
- Signing/checksum trust bootstrap and GitHub release publishing workflow.

## Roy repository development configuration
- Root `AGENTS.md`, `CLAUDE.md`, `.claude/skills/` and `.cursor/rules/` guide AI agents working **on Roy**. They are not part of distributable `content/`.
- Maintain dedicated authoring and CLI-maintenance guidance for development agents.

## MVP implementation choices (2026-12)
These resolve the open choices above for the first release; revisit deliberately.
- Manifest schema: `content/<category>/category.toml` plus per-component `roy.toml` (`id`, `category`, `type`, `name`, `version`, `description`, optional `globs`, `tools`). Body files carry no frontmatter; adapters generate it. Discovery walks manifests; no names are hardcoded. No dependency resolution yet.
- Content source: the library is bundled into the binary at build time (`build.rs` reads only `content/`). Content updates ship with CLI releases (`roy upgrade`, then `roy update`). `ROY_CONTENT_DIR` overrides the library for authoring and tests.
- Adapter paths: see `adapters/README.md` (verified 2026-12-15). Workflows map to user-invoked skills; Codex rules and global Cursor rules are reported unsupported; Roy does not modify root `AGENTS.md`/`CLAUDE.md`.
- Codex detection uses `.codex/` or `.agents/`; `AGENTS.md` alone is ambiguous and requires `--tool codex`.
- Registry: `~/.config/roy/registry.json` (`$XDG_CONFIG_HOME`/`$ROY_CONFIG_DIR` respected) on macOS and Linux, atomic rename writes, an OS advisory file lock (released automatically if the process dies); dry runs take no lock and create nothing. Interrupted installs recover because files byte-identical to desired content are adopted (content match, not name).
- `roy adopt` matches against the content bundled in the running Roy version only; files from other versions are reported, not adopted.
- Platforms: macOS (arm64, x86_64) and Linux (x86_64, arm64, static musl). Windows is not supported yet. Release trust is SHA-256 checksums from the same GitHub Release (no signing yet).
- Path safety: content paths must be plain relative segments; every destination must sit inside a tool container (`.claude/skills`, `.claude/rules`, `.cursor/skills`, `.cursor/rules`, `.agents/skills`). In project scope Roy refuses to write or delete through symlinked directories; global scope allows them (dotfile managers).
- Tool directories created by an explicit `--tool` are recorded per installation and do not widen automatic selections.

## Opt-in Codex instruction integration

- Standard install and update commands still leave root instruction files untouched.
- `roy codex-rules` previews a separate, project-only block in `AGENTS.md`. An
  explicit `--apply` adds or replaces it; `--remove --apply` removes only the
  intact block. The embedded checksum guards against accidental replacement of
  local edits. Text outside the block stays byte-for-byte intact.
- Only compatible repository-wide rules are included. We do not flatten
  file-scoped rules, write Codex command-approval policies, or change a user's
  Codex settings. The root block remains separate from normal installer ownership.
