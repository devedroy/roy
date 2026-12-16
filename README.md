# Roy

Roy installs reusable AI engineering content (**skills**, **rules** and
**workflows**) into the tools your repository already uses: Claude Code, Cursor
and Codex. It writes plain tool-native files (`.claude/skills/…`,
`.cursor/rules/…`, `.agents/skills/…`), tracks what it owns in a per-user
registry, and never touches files it did not install.

- No project-local `.roy/` directory, no symlinks, no submodules.
- Standard installs leave `AGENTS.md`, `CLAUDE.md`, tool settings and custom skills alone. Codex rule integration is an explicit opt-in.
- Local edits to Roy-installed files are detected and never overwritten.
- Users need no Rust, Cargo or Git: install a precompiled binary with `install.sh`.

## Installation

```sh
curl -fsSL https://github.com/devedroy/roy/releases/latest/download/install.sh | sh
```

The installer attached to
each release already knows its repository. It detects your OS and CPU, downloads
the matching release archive, verifies it against `SHA256SUMS`, and installs
`roy` into `~/.local/bin` (printing PATH instructions if needed).

Options (environment variables):

| variable | default | meaning |
|----------|---------|---------|
| `ROY_VERSION` | latest | release tag to install, e.g. `v0.1.0` |
| `ROY_INSTALL_DIR` | `~/.local/bin` | destination directory |
| `ROY_REPO` | set by the release | `<owner>/roy`; required when running `install.sh` from a source checkout |

```sh
curl -fsSL https://github.com/devedroy/roy/releases/latest/download/install.sh | ROY_VERSION=v0.1.0 sh
```

### Supported platforms

| OS | CPU | release target |
|----|-----|----------------|
| macOS | Apple Silicon | `aarch64-apple-darwin` |
| macOS | Intel | `x86_64-apple-darwin` |
| Linux | x86_64 | `x86_64-unknown-linux-musl` (static) |
| Linux | ARM64 | `aarch64-unknown-linux-musl` (static) |

Not supported yet: Windows (use WSL with the Linux build), 32-bit and other
architectures. `install.sh` exits with a clear message on unsupported platforms.

## Quick start

```sh
cd my-repo            # contains .claude/ (and/or .cursor/, .codex/)
roy list              # available content and what is installed here
roy add android ai    # install two categories into every detected tool
roy doctor            # check state
```

## Commands

| command | what it does |
|---------|--------------|
| `roy init [items…]` | Show detected tools and install content; prompts for categories (and tools, if none are detected) when run interactively. |
| `roy add <items…>` | Install categories (`android`) or components (`android/debugging`). |
| `roy list` | List available categories/components, tool support, and installed content. |
| `roy sync` | Install already-selected content into newly detected tools. Additive only. |
| `roy update` | `sync`, then update installed content to the versions bundled with this Roy, restoring missing files and removing content that left the library (if unmodified). |
| `roy update --no-sync` | Update registered tools only; do not pick up new tools. |
| `roy update --all` | Update every registered installation (all repositories and global). |
| `roy remove <items…>` | Remove categories/components. Only unmodified Roy-managed files are deleted. |
| `roy doctor` | Report registry state, detected vs. synchronized tools, missing/modified/outdated files. Exits 1 if action is needed. |
| `roy adopt` | Register Roy content already present (e.g. committed in a cloned repo) when it matches this Roy version byte-for-byte. |
| `roy upgrade` | Upgrade the `roy` binary from the latest verified GitHub Release (`--to v0.2.0` for a specific one). |

Global flags (all commands): `--global`, `--tool claude|cursor|codex` (repeatable
or comma-separated), `--dry-run`, `--quiet`/`-q` (hide progress markers),
`--no-animated` (markers without spinners).

In an interactive terminal, `init`, `add`, `sync`, `update` and `upgrade` show
progress markers and spinners on stderr. They are disabled when stdout or
stderr is redirected or piped, when `TERM=dumb`, and with `--quiet`; `NO_COLOR`
disables color. Redirected output is exactly the plain command output.

## Tool detection and selection

Without `--tool`, Roy installs into every tool detected in the repository root
(the nearest ancestor containing `.git`):

| tool | detected by |
|------|-------------|
| Claude Code | `.claude/`, `CLAUDE.md`, `CLAUDE.local.md` |
| Cursor | `.cursor/`, `.cursorrules` |
| Codex | `.codex/`, `.agents/` |

`AGENTS.md` alone does not imply Codex (Cursor and Claude read it too); use
`--tool codex` explicitly. If nothing is detected, Roy asks you to pass `--tool`.

Roy remembers how tools were chosen for each selected item:

- **Automatic** (`roy add android`): when the repository later gains `.cursor/`,
  `roy sync` / `roy update` installs Android content into Cursor too.
- **Explicit** (`roy add android --tool claude`): sticky. Roy never expands it to
  other tools automatically. Add more with `roy add android --tool cursor`.

If a tool's configuration disappears, Roy skips it and reports it; it never
deletes or recreates content because of that.

If `--tool` makes Roy create a tool's directory (e.g. `.agents/` for Codex), that
directory does not count as "newly detected" for automatic selections. Use
`--tool` again to put other content there.

### What each tool receives

| content | Claude Code | Cursor | Codex |
|---------|-------------|--------|-------|
| skill | `.claude/skills/<name>/` | `.cursor/skills/<name>/` | `.agents/skills/<name>/` |
| rule | `.claude/rules/<name>.md` | `.cursor/rules/<name>.mdc` | unsupported (reported) |
| workflow | skill, invoked as `/<name>` | skill, invoked as `/<name>` | skill, invoked as `$<name>` |

Unsupported combinations are reported as `skipped` with the reason. Details and
sources: [adapters/](adapters/README.md).

## Selective installation

```sh
roy add ai                       # one category
roy add ios/debugging            # one component
roy add android ios --tool cursor
roy add common --dry-run         # preview only
```

## Opt-in Codex rules

Roy's normal install commands never change `AGENTS.md`. To apply a shared rule
to new coding tasks in Codex, preview it from the target repository, then apply it:

```sh
roy codex-rules common/self-explanatory-code
roy codex-rules common/self-explanatory-code --apply
```

Start a fresh Codex session after applying. This command keeps existing guidance
byte-for-byte and appends one managed Markdown block. Repository-specific
guidance takes precedence over the shared defaults. Pass a category (such as
`common`) or individual rule IDs. The selection replaces the whole Roy block;
repeat it to pull in rule updates after upgrading Roy. Normal `update` and
`remove` do not manage this block.

To remove it, preview with `roy codex-rules --remove`, then add `--apply`.
Roy refuses to overwrite or remove an edited or malformed block. It skips
file-scoped rules rather than turning them into repository-wide instructions.
This is project-only, not a way to modify `~/.codex/AGENTS.md`. See the
[Codex adapter](adapters/codex/README.md) for precedence and limits.

## Global installation

`--global` installs into your home directory (`~/.claude/`, `~/.cursor/`,
`~/.agents/`) for all projects:

```sh
roy add ai --global
roy update --global
roy remove ai --global
```

Cursor rules are not file-based at user level (they live in Cursor Settings), so
global Cursor rules are reported as unsupported.

## Updating content

Content ships inside each Roy release. To get new or updated content:

```sh
roy upgrade          # new Roy binary with new content
roy update --all     # apply it everywhere it is installed
```

`roy update` replaces a managed file only if it is unchanged since Roy wrote it.
Locally modified files are reported as `MODIFIED` and left alone. To take the new
version, delete or move your copy and run `roy update` again.

## Conflicts and ownership

| situation | behavior |
|-----------|----------|
| file Roy wants to create already exists, different content | `CONFLICT`, left unchanged |
| file already exists with identical content | adopted (content match, never by name) |
| managed file edited locally | `MODIFIED`, never overwritten |
| `roy remove` on an edited file | file kept, ownership `released` |
| managed file deleted locally | restored by `add`/`sync`/`update` (use `roy remove` to deselect) |
| a directory on the path is a symlink (project scope) | `CONFLICT`; Roy never writes or deletes through symlinked directories in a repository. In `--global` scope symlinked tool directories (dotfile managers) are allowed. |
| selected item missing from the current library (older Roy, partial `ROY_CONTENT_DIR`) | reported; its files are kept, not removed |

The registry lives at `~/.config/roy/registry.json` (or `$XDG_CONFIG_HOME/roy`,
or `$ROY_CONFIG_DIR`). It records each installation's scope, root path, git
remote, selections, tool mode, and every managed file with tool, component,
version and SHA-256. Writes are atomic; an OS file lock prevents concurrent runs.
`--dry-run` reads the registry but creates or changes nothing.

## Removing content

```sh
roy remove android               # everywhere it was installed
roy remove android --tool cursor # only from Cursor (and stop syncing it there)
roy remove ai/implementation-planning
```

Components installed through a category must be removed via the category.
Removing deletes only unchanged Roy-managed files and empty directories Roy
created inside `skills/`/`rules/`; those containers themselves are kept.

## Cloned repositories

The registry is per machine. After cloning a repository that already contains
Roy-installed files, run:

```sh
roy adopt     # registers files identical to this Roy version's content
roy update
```

Files that differ (edited, or from a different Roy version) are reported and not
adopted.

## Upgrading the CLI

```sh
roy upgrade              # latest release
roy upgrade --to v0.2.0  # specific release
roy upgrade --dry-run
```

`roy upgrade` downloads the archive for your platform, verifies its SHA-256
against the release's `SHA256SUMS`, checks the new binary reports the expected
version, then atomically replaces the current executable. On any failure the
existing binary is left untouched. It needs `curl` (or `wget`) and `tar`.

## Adding content (no Rust changes)

Content lives in `content/<category>/`. Categories and components are discovered
from manifests; nothing is hardcoded.

1. New category (optional): `content/<category>/category.toml`

   ```toml
   description = "What this category covers."
   ```

2. New component: a directory with `roy.toml` and a body file.

   ```text
   content/android/skills/gradle-debugging/
     roy.toml
     SKILL.md            # skills; may include extra files (scripts/, references/)
   content/android/rules/compose/
     roy.toml
     RULE.md             # rules
   content/ai/workflows/code-review/
     roy.toml
     WORKFLOW.md         # workflows
   ```

   ```toml
   id = "android/gradle-debugging"   # <category>/<directory>; never rename once released
   category = "android"              # must match the top-level directory
   type = "skill"                    # skill | rule | workflow
   name = "android-gradle-debugging" # installed name: lowercase, digits, hyphens; unique
   version = "1.0.0"                 # bump whenever the content changes
   description = "Diagnose Gradle build failures. Use when a build or sync fails."
   # globs = ["**/*.gradle.kts"]     # rules only: apply to matching files
   # tools = ["claude", "cursor"]    # optional: restrict to some tools
   ```

   Body files contain Markdown **without** YAML frontmatter; Roy generates the
   frontmatter each tool needs from `roy.toml`.

3. Try it without rebuilding:

   ```sh
   ROY_CONTENT_DIR=$PWD/content roy list
   cd /path/to/test-repo && ROY_CONTENT_DIR=/path/to/roy/content roy add android/gradle-debugging --dry-run
   ```

4. Run `cargo test` (validates the bundled library) and release a new version;
   users get it with `roy upgrade` + `roy update`.

Roy's own development configuration (`.claude/`, `.cursor/`, root `AGENTS.md`,
`CLAUDE.md`) is never distributed: only `content/` is bundled (`build.rs`), and a
test asserts this.

## Known limitations

- Content updates ship with Roy releases; there is no separate content channel.
- `roy adopt` recognizes only content identical to the running Roy version.
- Skill resource files are installed without the executable bit; invoke scripts
  as `sh scripts/x.sh` in skill instructions.
- Removing content also removes empty directories under `skills/` that match a
  Roy skill name, even if they existed (empty) before Roy installed it.
- Codex rules require the explicit AGENTS.md integration; global Cursor rules are unsupported.
- No Windows support; release trust is SHA-256 from the same release (no signing).

## Troubleshooting

| symptom | fix |
|---------|-----|
| `no supported AI tool configuration detected` | Create the tool's directory (e.g. `mkdir .claude`) or pass `--tool claude`. |
| `CONFLICT … not managed by Roy` | A file with that name already exists. Rename/move it, or keep yours. |
| `MODIFIED … your changes are preserved` | You edited a Roy file. Keep it, or delete it and run `roy update` for the new version. |
| `no Roy installation is registered` | Run `roy add …`, or `roy adopt` in a cloned repo. |
| `another roy process is running` | Another `roy` holds the registry lock; wait for it. The OS releases the lock automatically if a process is killed. |
| `registry … is corrupt` | Move `registry.json` aside, then run `roy adopt` in each repository. |
| `roy: command not found` after install | Add `~/.local/bin` to `PATH` as the installer printed. |
| `does not know its release repository` | Set `ROY_REPO=<owner>/roy` (only for locally built binaries). |

`roy doctor` summarizes most problems.

## Publishing a GitHub Release

1. Bump `version` in `Cargo.toml` (and component versions for changed content),
   run `cargo build` to refresh `Cargo.lock`, and commit.
2. Tag and push:

   ```sh
   git tag v0.1.0
   git push origin v0.1.0
   ```

3. `.github/workflows/release.yml` verifies the tag matches `Cargo.toml`, runs
   the tests, builds the four targets, packages
   `roy-<tag>-<target>.tar.gz`, writes `SHA256SUMS`, and publishes a release with
   those files plus `install.sh` (with the repository filled in).

## Development

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
sh tests/install_sh.sh   # installer end-to-end test against a local fake release
```

Tests use temporary directories and override `HOME` and `ROY_CONFIG_DIR`; they
never touch real configuration. See
[docs/DEVELOPING-WITH-AGENTS.md](docs/DEVELOPING-WITH-AGENTS.md) and
[docs/DECISIONS.md](docs/DECISIONS.md).

## License

MIT
