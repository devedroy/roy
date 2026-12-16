//! End-to-end tests against temporary fixture repositories.
//!
//! Every test sets HOME and ROY_CONFIG_DIR to temporary directories, so real
//! user configuration and registries are never read or modified.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ROY: &str = env!("CARGO_BIN_EXE_roy");

struct Env {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    config: PathBuf,
    repo: PathBuf,
    content: Option<PathBuf>,
}

impl Env {
    fn new() -> Env {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().canonicalize().unwrap();
        let home = base.join("home");
        let repo = base.join("repo");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(repo.join(".git")).unwrap();
        Env {
            config: base.join("config"),
            home,
            repo,
            content: None,
            _tmp: tmp,
        }
    }

    /// Uses a private, editable content library instead of the bundled one.
    fn with_fixture_content(mut self) -> Env {
        let dir = self.home.parent().unwrap().join("content");
        write(
            &dir.join("mobile/category.toml"),
            "description = \"Mobile\"\n",
        );
        write_component(
            &dir,
            "mobile",
            "skills",
            "debugging",
            "skill",
            "mobile-debugging",
            "1.0.0",
            "# Debug v1\n",
        );
        write_component(
            &dir,
            "mobile",
            "rules",
            "style",
            "rule",
            "mobile-style",
            "1.0.0",
            "# Style v1\n",
        );
        write(
            &dir.join("tools/category.toml"),
            "description = \"Tools\"\n",
        );
        write_component(
            &dir,
            "tools",
            "workflows",
            "plan",
            "workflow",
            "tools-plan",
            "1.0.0",
            "# Plan v1\n",
        );
        self.content = Some(dir);
        self
    }

    fn content(&self) -> &Path {
        self.content.as_ref().unwrap()
    }

    fn roy_in(&self, cwd: &Path, args: &[&str]) -> Output {
        let mut cmd = Command::new(ROY);
        cmd.args(args)
            .current_dir(cwd)
            .env("HOME", &self.home)
            .env("ROY_CONFIG_DIR", &self.config)
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("ROY_CONTENT_DIR");
        if let Some(c) = &self.content {
            cmd.env("ROY_CONTENT_DIR", c);
        }
        cmd.output().unwrap()
    }

    fn roy(&self, args: &[&str]) -> Output {
        self.roy_in(&self.repo, args)
    }

    /// Runs roy and asserts success, returning stdout.
    fn ok(&self, args: &[&str]) -> String {
        let out = self.roy(args);
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        assert!(
            out.status.success(),
            "roy {args:?} failed\nstdout:\n{stdout}\nstderr:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        stdout
    }

    fn fail(&self, args: &[&str]) -> String {
        let out = self.roy(args);
        assert!(!out.status.success(), "roy {args:?} unexpectedly succeeded");
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.repo.join(rel)
    }

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.path(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
    }

    fn registry(&self) -> serde_json::Value {
        serde_json::from_slice(&fs::read(self.config.join("registry.json")).unwrap()).unwrap()
    }

    /// All files in the repository (excluding .git), sorted.
    fn tree(&self) -> Vec<String> {
        let mut out = Vec::new();
        walk(&self.repo, &self.repo, &mut out);
        out.sort();
        out
    }
}

fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.file_name().unwrap() == ".git" {
            continue;
        }
        if p.is_dir() {
            walk(&p, root, out);
        } else {
            out.push(p.strip_prefix(root).unwrap().to_string_lossy().to_string());
        }
    }
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[allow(clippy::too_many_arguments)]
fn write_component(
    root: &Path,
    cat: &str,
    group: &str,
    dir: &str,
    kind: &str,
    name: &str,
    version: &str,
    body: &str,
) {
    let base = root.join(cat).join(group).join(dir);
    write(
        &base.join("roy.toml"),
        &format!(
            "id = \"{cat}/{dir}\"\ncategory = \"{cat}\"\ntype = \"{kind}\"\nname = \"{name}\"\nversion = \"{version}\"\ndescription = \"{name} description\"\n"
        ),
    );
    let entry = match kind {
        "skill" => "SKILL.md",
        "rule" => "RULE.md",
        _ => "WORKFLOW.md",
    };
    write(&base.join(entry), body);
}

// ------------------------------------------------------------ A-D detection

#[test]
fn a_empty_repository_requires_explicit_tool() {
    let env = Env::new();
    let err = env.fail(&["add", "android"]);
    assert!(
        err.contains("no supported AI tool configuration detected"),
        "{err}"
    );
    assert!(env.tree().is_empty(), "nothing may be written");
    assert!(!env.config.join("registry.json").exists());

    env.ok(&["add", "android", "--tool", "claude"]);
    assert!(env
        .path(".claude/skills/android-debugging/SKILL.md")
        .exists());
    assert!(!env.path(".cursor").exists());
}

#[test]
fn b_claude_only_repository_installs_into_claude() {
    let env = Env::new();
    write(&env.path("CLAUDE.md"), "# Project instructions\n");
    env.ok(&["add", "android"]);
    let skill = env.read(".claude/skills/android-debugging/SKILL.md");
    assert!(skill.starts_with("---\nname: android-debugging\ndescription: "));
    assert!(env
        .read(".claude/rules/android-kotlin-engineering.md")
        .starts_with("---\npaths:\n"));
    assert!(env
        .read(".claude/skills/android-investigate-issue/SKILL.md")
        .contains("disable-model-invocation: true"));
    assert_eq!(env.read("CLAUDE.md"), "# Project instructions\n");
    assert!(!env.path(".cursor").exists() && !env.path(".agents").exists());
}

#[test]
fn c_cursor_only_repository_installs_into_cursor() {
    let env = Env::new();
    fs::create_dir_all(env.path(".cursor/rules")).unwrap();
    env.ok(&["add", "ios"]);
    let rule = env.read(".cursor/rules/ios-swift-engineering.mdc");
    assert!(
        rule.contains("globs: **/*.swift\nalwaysApply: false\n"),
        "{rule}"
    );
    assert!(env.path(".cursor/skills/ios-debugging/SKILL.md").exists());
    assert!(!env.path(".claude").exists());
}

#[test]
fn d_both_tools_receive_content() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    fs::create_dir_all(env.path(".cursor")).unwrap();
    let out = env.ok(&["add", "ai"]);
    assert!(out.contains("claude, cursor (auto-detected)"), "{out}");
    for p in [
        ".claude/skills/repository-exploration/SKILL.md",
        ".claude/rules/ai-assisted-development.md",
        ".claude/skills/implementation-planning/SKILL.md",
        ".cursor/skills/repository-exploration/SKILL.md",
        ".cursor/rules/ai-assisted-development.mdc",
        ".cursor/skills/implementation-planning/SKILL.md",
    ] {
        assert!(env.path(p).exists(), "{p}");
    }
}

#[test]
fn codex_gets_skills_and_reports_unsupported_rules() {
    let env = Env::new();
    fs::create_dir_all(env.path(".codex")).unwrap();
    let out = env.ok(&["add", "android"]);
    assert!(env
        .path(".agents/skills/android-debugging/SKILL.md")
        .exists());
    assert!(env
        .path(".agents/skills/android-investigate-issue/SKILL.md")
        .exists());
    assert!(
        out.contains("skipped") && out.contains("android/kotlin-engineering (rule)"),
        "{out}"
    );
    assert!(
        out.contains("Codex has no native Markdown rule files"),
        "{out}"
    );
}

#[test]
fn agents_md_alone_does_not_imply_codex() {
    let env = Env::new();
    write(&env.path("AGENTS.md"), "# mine\n");
    let err = env.fail(&["add", "ai"]);
    assert!(err.contains("--tool codex"), "{err}");
    assert_eq!(env.read("AGENTS.md"), "# mine\n");
}

// --------------------------------------------- E existing custom configuration

#[test]
fn e_existing_custom_skills_and_conflicting_files_are_preserved() {
    let env = Env::new();
    write(&env.path(".claude/skills/my-skill/SKILL.md"), "mine\n");
    write(&env.path(".claude/settings.json"), "{\"x\":1}\n");
    write(&env.path("AGENTS.md"), "# agents\n");
    // An unmanaged file at a path Roy wants to use.
    write(
        &env.path(".claude/skills/android-debugging/SKILL.md"),
        "my own android skill\n",
    );

    let out = env.ok(&["add", "android"]);
    assert!(
        out.contains("CONFLICT") && out.contains("not managed by Roy"),
        "{out}"
    );
    assert_eq!(
        env.read(".claude/skills/android-debugging/SKILL.md"),
        "my own android skill\n"
    );
    assert_eq!(env.read(".claude/skills/my-skill/SKILL.md"), "mine\n");
    assert_eq!(env.read(".claude/settings.json"), "{\"x\":1}\n");
    assert_eq!(env.read("AGENTS.md"), "# agents\n");
    assert!(env
        .path(".claude/rules/android-kotlin-engineering.md")
        .exists());

    // Removal never touches the unmanaged file or unrelated content.
    env.ok(&["remove", "android"]);
    assert_eq!(
        env.read(".claude/skills/android-debugging/SKILL.md"),
        "my own android skill\n"
    );
    assert_eq!(env.read(".claude/skills/my-skill/SKILL.md"), "mine\n");
    assert!(!env
        .path(".claude/rules/android-kotlin-engineering.md")
        .exists());
}

// ---------------------------------------------------- F sync after new tool

#[test]
fn f_new_cursor_configuration_is_synchronized_by_update() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    env.ok(&["add", "android", "ai"]);
    assert!(!env.path(".cursor").exists());

    fs::create_dir_all(env.path(".cursor")).unwrap();
    let doctor = env.roy(&["doctor"]);
    assert!(
        String::from_utf8_lossy(&doctor.stdout).contains("unsynchronized tool(s) detected: cursor")
    );

    let out = env.ok(&["update"]);
    assert!(out.contains("newly detected tools: cursor"), "{out}");
    assert!(env
        .path(".cursor/skills/android-debugging/SKILL.md")
        .exists());
    assert!(env
        .path(".cursor/rules/ai-assisted-development.mdc")
        .exists());
    let reg = env.registry();
    let sels = reg["installations"][0]["selections"].as_array().unwrap();
    assert!(sels
        .iter()
        .all(|s| s["tools"] == serde_json::json!(["claude", "cursor"])));
    assert!(env.ok(&["update"]).contains("up to date"));
}

#[test]
fn sync_works_independently_and_update_no_sync_skips_detection() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    env.ok(&["add", "ai"]);
    fs::create_dir_all(env.path(".cursor")).unwrap();

    env.ok(&["update", "--no-sync"]);
    assert!(!env.path(".cursor/skills").exists());

    let out = env.ok(&["sync"]);
    assert!(out.contains("newly detected tools: cursor"), "{out}");
    assert!(env
        .path(".cursor/skills/repository-exploration/SKILL.md")
        .exists());
}

#[test]
fn explicit_tool_restriction_is_sticky() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    fs::create_dir_all(env.path(".cursor")).unwrap();
    env.ok(&["add", "ai", "--tool", "claude"]);
    assert!(!env.path(".cursor/skills").exists());

    for args in [&["sync"][..], &["update"][..], &["add", "ai"][..]] {
        env.ok(args);
        assert!(
            !env.path(".cursor/skills").exists(),
            "{args:?} expanded an explicit selection"
        );
    }
    assert_eq!(
        env.registry()["installations"][0]["selections"][0]["mode"],
        "explicit"
    );

    // Explicitly adding another tool is allowed.
    env.ok(&["add", "ai", "--tool", "cursor"]);
    assert!(env
        .path(".cursor/skills/repository-exploration/SKILL.md")
        .exists());
}

#[test]
fn update_with_tool_filter_never_touches_other_tools() {
    let env = Env::new().with_fixture_content();
    fs::create_dir_all(env.path(".claude")).unwrap();
    fs::create_dir_all(env.path(".cursor")).unwrap();
    env.ok(&["add", "mobile"]);
    write_component(
        env.content(),
        "mobile",
        "skills",
        "debugging",
        "skill",
        "mobile-debugging",
        "1.1.0",
        "# Debug v2\n",
    );

    env.ok(&["update", "--tool", "claude"]);
    assert!(env
        .read(".claude/skills/mobile-debugging/SKILL.md")
        .contains("Debug v2"));
    assert!(env
        .read(".cursor/skills/mobile-debugging/SKILL.md")
        .contains("Debug v1"));
}

#[test]
fn tool_configuration_disappearing_never_deletes_or_recreates() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    fs::create_dir_all(env.path(".cursor")).unwrap();
    env.ok(&["add", "ai"]);
    fs::remove_dir_all(env.path(".cursor")).unwrap();
    let out = env.ok(&["update"]);
    assert!(out.contains("no longer detected"), "{out}");
    assert!(
        !env.path(".cursor").exists(),
        "must not resurrect removed tool configuration"
    );
    assert!(env
        .path(".claude/skills/repository-exploration/SKILL.md")
        .exists());
}

// --------------------------------------- G locally modified content, updates

#[test]
fn g_updates_apply_to_unmodified_files_and_preserve_local_edits() {
    let env = Env::new().with_fixture_content();
    fs::create_dir_all(env.path(".claude")).unwrap();
    env.ok(&["add", "mobile"]);
    let edited = format!(
        "{}\nmy local note\n",
        env.read(".claude/skills/mobile-debugging/SKILL.md")
    );
    write(
        &env.path(".claude/skills/mobile-debugging/SKILL.md"),
        &edited,
    );

    write_component(
        env.content(),
        "mobile",
        "skills",
        "debugging",
        "skill",
        "mobile-debugging",
        "1.1.0",
        "# Debug v2\n",
    );
    write_component(
        env.content(),
        "mobile",
        "rules",
        "style",
        "rule",
        "mobile-style",
        "1.1.0",
        "# Style v2\n",
    );

    let dry = env.ok(&["update", "--dry-run"]);
    assert!(dry.contains("would update"), "{dry}");
    assert_eq!(env.read(".claude/rules/mobile-style.md"), "# Style v1\n");

    let out = env.ok(&["update"]);
    assert!(
        out.contains("MODIFIED") && out.contains("your changes are preserved"),
        "{out}"
    );
    assert!(out.contains("mobile/style 1.0.0 -> 1.1.0"), "{out}");
    assert_eq!(env.read(".claude/rules/mobile-style.md"), "# Style v2\n");
    assert_eq!(env.read(".claude/skills/mobile-debugging/SKILL.md"), edited);

    // Removal keeps the modified file but releases ownership.
    let out = env.ok(&["remove", "mobile"]);
    assert!(out.contains("released"), "{out}");
    assert_eq!(env.read(".claude/skills/mobile-debugging/SKILL.md"), edited);
    assert!(!env.path(".claude/rules/mobile-style.md").exists());
    assert!(
        !env.config.join("registry.json").exists()
            || env.registry()["installations"]
                .as_array()
                .unwrap()
                .is_empty()
    );
}

#[test]
fn new_content_is_discovered_without_code_changes() {
    let env = Env::new().with_fixture_content();
    fs::create_dir_all(env.path(".claude")).unwrap();
    env.ok(&["add", "mobile"]);
    write_component(
        env.content(),
        "mobile",
        "skills",
        "profiling",
        "skill",
        "mobile-profiling",
        "1.0.0",
        "# Profile\n",
    );
    fs::create_dir_all(env.content().join("mobile/skills/profiling/scripts")).unwrap();
    write(
        &env.content()
            .join("mobile/skills/profiling/scripts/trace.sh"),
        "echo trace\n",
    );

    assert!(env.ok(&["list"]).contains("mobile/profiling"));
    env.ok(&["update"]);
    assert!(env
        .path(".claude/skills/mobile-profiling/SKILL.md")
        .exists());
    assert_eq!(
        env.read(".claude/skills/mobile-profiling/scripts/trace.sh"),
        "echo trace\n"
    );
}

#[test]
fn files_dropped_from_content_are_removed_only_if_unmodified() {
    let env = Env::new().with_fixture_content();
    fs::create_dir_all(env.path(".claude")).unwrap();
    env.ok(&["add", "mobile", "tools"]);
    fs::remove_dir_all(env.content().join("mobile/rules")).unwrap();
    write(&env.path(".claude/skills/tools-plan/SKILL.md"), "edited\n");
    fs::remove_dir_all(env.content().join("tools")).unwrap();
    let out = env.ok(&["update"]);
    assert!(!env.path(".claude/rules/mobile-style.md").exists(), "{out}");
    assert_eq!(env.read(".claude/skills/tools-plan/SKILL.md"), "edited\n");
}

// -------------------------------------------------------- component selection

#[test]
fn component_selection_installs_only_that_component() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    env.ok(&["add", "ios/debugging"]);
    assert!(env.path(".claude/skills/ios-debugging/SKILL.md").exists());
    assert!(!env.path(".claude/rules").exists());
    assert!(!env.path(".claude/skills/ios-investigate-issue").exists());

    env.ok(&["add", "ai"]);
    let err = env.fail(&["remove", "ai/repository-exploration"]);
    assert!(err.contains("part of category 'ai'"), "{err}");
    let err = env.fail(&["add", "nope"]);
    assert!(err.contains("unknown category or component"), "{err}");
}

// ---------------------------------------------- idempotence, dry-run, removal

#[test]
fn repeated_installation_is_idempotent() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    env.ok(&["add", "android", "ai", "common"]);
    let tree = env.tree();
    let reg = env.registry()["installations"][0]["files"].clone();
    let out = env.ok(&["add", "android", "ai", "common"]);
    assert!(
        out.contains("up to date") && !out.contains("created"),
        "{out}"
    );
    assert_eq!(env.tree(), tree);
    assert_eq!(env.registry()["installations"][0]["files"], reg);
}

#[test]
fn dry_run_writes_nothing() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    let out = env.ok(&["add", "android", "--dry-run"]);
    assert!(out.contains("would create"), "{out}");
    assert!(!env.path(".claude/skills").exists());
    assert!(
        !env.config.exists(),
        "dry run must not create the config directory"
    );

    env.ok(&["add", "android"]);
    let registry = fs::read(env.config.join("registry.json")).unwrap();
    let tree = env.tree();
    let out = env.ok(&["remove", "android", "--dry-run"]);
    assert!(out.contains("would remove"), "{out}");
    assert_eq!(env.tree(), tree);
    assert_eq!(
        fs::read(env.config.join("registry.json")).unwrap(),
        registry
    );
}

#[test]
fn removal_by_tool_keeps_other_tools_and_stops_resync() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    fs::create_dir_all(env.path(".cursor")).unwrap();
    env.ok(&["add", "ai"]);
    env.ok(&["remove", "ai", "--tool", "cursor"]);
    assert!(!env.path(".cursor/skills/repository-exploration").exists());
    assert!(
        env.path(".cursor").is_dir(),
        "tool configuration directory is kept"
    );
    assert!(env
        .path(".claude/skills/repository-exploration/SKILL.md")
        .exists());
    env.ok(&["update"]);
    assert!(!env.path(".cursor/skills/repository-exploration").exists());
}

#[test]
fn removal_cleans_only_roy_created_directories() {
    let env = Env::new();
    write(&env.path(".claude/skills/keep/SKILL.md"), "keep\n");
    env.ok(&["add", "ai"]);
    env.ok(&["remove", "ai"]);
    assert_eq!(env.tree(), vec![".claude/skills/keep/SKILL.md".to_string()]);
    assert!(
        env.path(".claude/rules").is_dir(),
        "container directories are never deleted"
    );
}

// ------------------------------------------------- registry and interruption

#[test]
fn registry_records_installation_metadata_outside_repository() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    fs::create_dir_all(env.path("sub/dir")).unwrap();
    // Running from a subdirectory targets the repository root.
    let out = env.roy_in(&env.path("sub/dir"), &["add", "common"]);
    assert!(out.status.success());
    let reg = env.registry();
    let inst = &reg["installations"][0];
    assert_eq!(inst["scope"], "project");
    assert_eq!(inst["root"], env.repo.to_string_lossy().as_ref());
    assert_eq!(inst["selections"][0]["item"], "common");
    assert_eq!(inst["selections"][0]["mode"], "auto");
    let file = &inst["files"][0];
    assert_eq!(file["path"], ".claude/rules/repository-safety.md");
    assert_eq!(file["tool"], "claude");
    assert_eq!(file["component"], "common/repository-safety");
    assert_eq!(file["version"], "1.0.0");
    assert_eq!(file["sha256"].as_str().unwrap().len(), 64);
    assert!(!env.path(".roy").exists(), "no project-local Roy directory");
}

#[test]
fn interrupted_install_recovers_by_content_match() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    env.ok(&["add", "ai"]);
    // Simulate a crash after files were written but before the registry was saved.
    fs::remove_file(env.config.join("registry.json")).unwrap();
    let out = env.ok(&["add", "ai"]);
    assert!(
        out.contains("adopted") && out.contains("identical content"),
        "{out}"
    );
    assert_eq!(
        env.registry()["installations"][0]["files"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn corrupt_registry_is_never_overwritten() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    write(&env.config.join("registry.json"), "{ not json");
    let err = env.fail(&["add", "ai"]);
    assert!(err.contains("corrupt"), "{err}");
    assert_eq!(
        fs::read_to_string(env.config.join("registry.json")).unwrap(),
        "{ not json"
    );
    assert!(!env.path(".claude/skills").exists());
}

#[test]
fn concurrent_lock_blocks_mutation() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    fs::create_dir_all(&env.config).unwrap();
    // Hold the real OS lock, as a concurrently running roy would.
    let held = fs::File::create(env.config.join("registry.lock")).unwrap();
    held.lock().unwrap();
    let err = env.fail(&["add", "ai"]);
    assert!(err.contains("another roy process"), "{err}");
    assert!(!env.path(".claude/skills").exists());
    drop(held);
    // A leftover lock file from a killed process does not block anything.
    env.ok(&["add", "ai"]);
}

#[test]
fn unwritable_destination_fails_cleanly_and_records_progress() {
    use std::os::unix::fs::PermissionsExt;
    let env = Env::new();
    fs::create_dir_all(env.path(".claude/rules")).unwrap();
    fs::set_permissions(env.path(".claude/rules"), fs::Permissions::from_mode(0o555)).unwrap();
    let err = env.fail(&["add", "common", "ai"]);
    fs::set_permissions(env.path(".claude/rules"), fs::Permissions::from_mode(0o755)).unwrap();
    assert!(err.contains("re-run"), "{err}");
    // Retrying after fixing permissions completes the installation.
    env.ok(&["add", "common", "ai"]);
    assert!(env.path(".claude/rules/repository-safety.md").exists());
    assert!(env.ok(&["add", "common", "ai"]).contains("up to date"));
}

// ------------------------------------------- H clone without registry, adopt

#[test]
fn h_cloned_repository_without_registry_can_adopt() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    env.ok(&["add", "android"]);
    let edited = env.path(".claude/skills/android-debugging/SKILL.md");
    fs::write(&edited, "teammate edit\n").unwrap();
    // A different machine: same files, empty registry.
    fs::remove_dir_all(&env.config).unwrap();

    let err = env.fail(&["update"]);
    assert!(err.contains("roy adopt"), "{err}");
    let doctor = String::from_utf8_lossy(&env.roy(&["doctor"]).stdout).to_string();
    assert!(doctor.contains("roy adopt"), "{doctor}");

    let out = env.ok(&["adopt"]);
    assert!(out.contains("not adopted"), "{out}");
    let reg = env.registry();
    let files = reg["installations"][0]["files"].as_array().unwrap();
    assert_eq!(files.len(), 2, "only byte-identical files are adopted");
    assert!(files
        .iter()
        .all(|f| f["path"] != ".claude/skills/android-debugging/SKILL.md"));
    // Partial category match is registered per component.
    let items: Vec<&str> = reg["installations"][0]["selections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["item"].as_str().unwrap())
        .collect();
    assert_eq!(
        items,
        vec!["android/investigate-issue", "android/kotlin-engineering"]
    );
    env.ok(&["remove", "android/kotlin-engineering"]);
    assert!(!env
        .path(".claude/rules/android-kotlin-engineering.md")
        .exists());
    assert_eq!(fs::read_to_string(&edited).unwrap(), "teammate edit\n");
}

#[test]
fn adopt_registers_whole_categories() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    env.ok(&["add", "ai"]);
    fs::remove_dir_all(&env.config).unwrap();
    env.ok(&["adopt"]);
    assert_eq!(
        env.registry()["installations"][0]["selections"][0]["item"],
        "ai"
    );
}

// ------------------------------------------------------------- global scope

#[test]
fn global_installation_uses_home_and_reports_cursor_rules_unsupported() {
    let env = Env::new();
    fs::create_dir_all(env.home.join(".claude")).unwrap();
    fs::create_dir_all(env.home.join(".cursor")).unwrap();
    let out = env.ok(&["add", "ai", "--global"]);
    assert!(env
        .home
        .join(".claude/skills/repository-exploration/SKILL.md")
        .exists());
    assert!(env
        .home
        .join(".claude/rules/ai-assisted-development.md")
        .exists());
    assert!(env
        .home
        .join(".cursor/skills/repository-exploration/SKILL.md")
        .exists());
    assert!(!env.home.join(".cursor/rules").exists());
    assert!(
        out.contains("Cursor user rules are configured in Cursor Settings"),
        "{out}"
    );
    assert!(env.tree().is_empty(), "project untouched");
    assert_eq!(env.registry()["installations"][0]["scope"], "global");
    env.ok(&["update", "--global"]);
    env.ok(&["remove", "ai", "--global"]);
    assert!(!env
        .home
        .join(".claude/skills/repository-exploration")
        .exists());
}

#[test]
fn update_all_covers_every_registered_installation() {
    let env = Env::new().with_fixture_content();
    fs::create_dir_all(env.path(".claude")).unwrap();
    fs::create_dir_all(env.home.join(".claude")).unwrap();
    env.ok(&["add", "mobile"]);
    env.ok(&["add", "mobile", "--global"]);
    write_component(
        env.content(),
        "mobile",
        "rules",
        "style",
        "rule",
        "mobile-style",
        "2.0.0",
        "# Style v2\n",
    );
    env.ok(&["update", "--all"]);
    assert_eq!(env.read(".claude/rules/mobile-style.md"), "# Style v2\n");
    assert_eq!(
        fs::read_to_string(env.home.join(".claude/rules/mobile-style.md")).unwrap(),
        "# Style v2\n"
    );
}

#[test]
fn home_directory_is_not_a_project() {
    let env = Env::new();
    fs::create_dir_all(env.home.join(".claude")).unwrap();
    let out = env.roy_in(&env.home, &["add", "ai"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--global"));
}

// ---------------------------------------------------------- init, list, misc

#[test]
fn init_noninteractive() {
    let env = Env::new();
    fs::create_dir_all(env.path(".cursor")).unwrap();
    assert!(env.fail(&["init"]).contains("specify what to install"));
    let out = env.ok(&["init", "common"]);
    assert!(out.contains("detected tools: cursor"), "{out}");
    assert!(env.path(".cursor/rules/repository-safety.mdc").exists());
}

#[test]
fn list_shows_available_and_installed_content() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    let out = env.ok(&["list"]);
    for id in [
        "android/debugging",
        "ios/swift-engineering",
        "ai/implementation-planning",
        "common/repository-safety",
    ] {
        assert!(out.contains(id), "{id} missing from list");
    }
    assert!(out.contains("codex: unsupported"));
    env.ok(&["add", "common"]);
    assert!(env
        .ok(&["list"])
        .contains("common/repository-safety       claude  1.0.0"));
}

#[test]
fn self_explanatory_code_rule_installs_in_native_rule_locations() {
    let env = Env::new();
    for dir in [".claude", ".cursor", ".codex"] {
        fs::create_dir_all(env.path(dir)).unwrap();
    }
    let out = env.ok(&["add", "common/self-explanatory-code"]);
    let claude = env.read(".claude/rules/self-explanatory-code.md");
    let cursor = env.read(".cursor/rules/self-explanatory-code.mdc");
    assert!(claude.contains("# Self-explanatory code"));
    assert!(cursor.contains("# Self-explanatory code"));
    assert!(
        out.contains("skipped") && out.contains("Codex has no native Markdown rule files"),
        "{out}"
    );
    assert!(!env.path("AGENTS.md").exists());
}

#[test]
fn codex_rules_preview_apply_and_remove_only_the_managed_block() {
    let env = Env::new();
    let rule = "common/self-explanatory-code";
    let user = "# Project instructions\r\n\r\nKeep tests local.";
    write(&env.path("AGENTS.md"), user);
    let preview = env.ok(&["codex-rules", rule]);
    assert!(preview.contains("# Self-explanatory code"), "{preview}");
    assert_eq!(env.read("AGENTS.md"), user);
    assert!(!env.config.exists());

    env.ok(&["codex-rules", rule, "--apply", "--dry-run"]);
    assert_eq!(env.read("AGENTS.md"), user);
    env.ok(&["codex-rules", rule, "--apply"]);
    let installed = env.read("AGENTS.md");
    assert!(installed.starts_with(user));
    assert_eq!(installed.matches("# Self-explanatory code").count(), 1);
    assert!(!env.path(".codex/rules").exists());
    env.ok(&["codex-rules", rule, "--apply"]);
    assert_eq!(env.read("AGENTS.md"), installed);

    env.ok(&["codex-rules", "common/repository-safety", "--apply"]);
    let updated = env.read("AGENTS.md");
    assert!(updated.starts_with(user));
    assert!(updated.contains("# Repository safety"));
    assert!(!updated.contains("# Self-explanatory code"));

    let with_suffix = format!("{updated}\n## More project instructions\n");
    write(&env.path("AGENTS.md"), &with_suffix);
    let preview = env.ok(&["codex-rules", "--remove"]);
    assert!(preview.contains("Would remove"), "{preview}");
    assert_eq!(env.read("AGENTS.md"), with_suffix);
    env.ok(&["codex-rules", "--remove", "--apply"]);
    assert_eq!(
        env.read("AGENTS.md"),
        format!("{user}\n## More project instructions\n")
    );
}

#[test]
fn codex_rules_refuses_to_replace_or_remove_a_locally_edited_block() {
    let env = Env::new();
    env.ok(&["codex-rules", "common/self-explanatory-code", "--apply"]);
    let edited = env
        .read("AGENTS.md")
        .replace("# Self-explanatory code", "# Our coding habits");
    write(&env.path("AGENTS.md"), &edited);
    let out = env.fail(&["codex-rules", "common", "--apply"]);
    assert!(out.contains("modified or malformed"), "{out}");
    let out = env.fail(&["codex-rules", "--remove", "--apply"]);
    assert!(out.contains("modified or malformed"), "{out}");
    assert_eq!(env.read("AGENTS.md"), edited);
}

#[test]
fn codex_rules_blocks_an_override_or_symlink_and_leaves_the_target_unchanged() {
    let env = Env::new();
    write(&env.path("AGENTS.override.md"), "Override");
    let out = env.fail(&["codex-rules", "common", "--apply"]);
    assert!(out.contains("takes precedence"), "{out}");
    assert!(!env.path("AGENTS.md").exists());
    fs::remove_file(env.path("AGENTS.override.md")).unwrap();

    write(&env.path("local-guidance.md"), "User-owned");
    std::os::unix::fs::symlink(env.path("local-guidance.md"), env.path("AGENTS.md")).unwrap();
    let out = env.fail(&["codex-rules", "common", "--apply"]);
    assert!(out.contains("will not follow symlinks"), "{out}");
    assert_eq!(env.read("local-guidance.md"), "User-owned");
}

#[test]
fn codex_rules_does_not_expand_file_scoped_rules_to_the_whole_repository() {
    let env = Env::new();
    let out = env.fail(&["codex-rules", "android/kotlin-engineering", "--apply"]);
    assert!(out.contains("file-scoped rules"), "{out}");
    assert!(!env.path("AGENTS.md").exists());
}

#[test]
fn invalid_content_library_is_reported() {
    let env = Env::new().with_fixture_content();
    write(
        &env.content().join("mobile/skills/debugging/SKILL.md"),
        "---\nname: x\n---\n",
    );
    let err = env.fail(&["list"]);
    assert!(err.contains("frontmatter"), "{err}");
}

// ------------------------------------------------------------------ upgrade

fn fake_release(dir: &Path, tag: &str, version_output: &str) -> PathBuf {
    let target = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "aarch64-apple-darwin",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("linux", "x86_64") => "x86_64-unknown-linux-musl",
        _ => "aarch64-unknown-linux-musl",
    };
    let name = format!("roy-{tag}-{target}");
    let stage = dir.join(&name);
    write(
        &stage.join("roy"),
        &format!("#!/bin/sh\necho '{version_output}'\n"),
    );
    let asset = format!("{name}.tar.gz");
    assert!(Command::new("tar")
        .args(["-czf", &asset, &name])
        .current_dir(dir)
        .status()
        .unwrap()
        .success());
    let sha = sha256_file(&dir.join(&asset));
    write(&dir.join("SHA256SUMS"), &format!("{sha}  {asset}\n"));
    dir.to_path_buf()
}

fn sha256_file(p: &Path) -> String {
    let out = Command::new("shasum").args(["-a", "256"]).arg(p).output();
    let out = match out {
        Ok(o) if o.status.success() => o,
        _ => Command::new("sha256sum").arg(p).output().unwrap(),
    };
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap()
        .to_string()
}

fn installed_copy(env: &Env) -> PathBuf {
    let bin = env.home.join("bin/roy");
    fs::create_dir_all(bin.parent().unwrap()).unwrap();
    fs::copy(ROY, &bin).unwrap();
    bin
}

fn output_when_executable_is_ready(command: &mut Command) -> Output {
    for _ in 0..5 {
        match command.output() {
            Err(error) if error.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            result => return result.unwrap(),
        }
    }
    command.output().unwrap()
}

fn run_upgrade(env: &Env, bin: &Path, release: &Path, extra: &[&str]) -> Output {
    let mut command = Command::new(bin);
    command
        .arg("upgrade")
        .args(extra)
        .env("HOME", &env.home)
        .env("ROY_CONFIG_DIR", &env.config)
        .env("ROY_REPO", "example/roy")
        .env(
            "ROY_RELEASE_BASE_URL",
            format!("file://{}", release.display()),
        )
        .env(
            "ROY_RELEASE_API_URL",
            format!("file://{}/latest.json", release.display()),
        );
    output_when_executable_is_ready(&mut command)
}

#[test]
fn upgrade_replaces_binary_after_verifying_checksum() {
    let env = Env::new();
    let release = fake_release(&env.home.join("release"), "v9.9.9", "roy 9.9.9");
    write(&release.join("latest.json"), "{\"tag_name\": \"v9.9.9\"}");
    let bin = installed_copy(&env);

    let out = run_upgrade(&env, &bin, &release, &["--dry-run"]);
    assert!(String::from_utf8_lossy(&out.stdout).contains("would download"));
    assert_eq!(fs::read(&bin).unwrap(), fs::read(ROY).unwrap());

    let out = run_upgrade(&env, &bin, &release, &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let version = output_when_executable_is_ready(Command::new(&bin).arg("--version"));
    assert_eq!(String::from_utf8_lossy(&version.stdout).trim(), "roy 9.9.9");
}

#[test]
fn upgrade_rejects_bad_checksum_and_keeps_binary() {
    let env = Env::new();
    let release = fake_release(&env.home.join("release"), "v9.9.9", "roy 9.9.9");
    write(
        &release.join("SHA256SUMS"),
        &format!("{}  roy-v9.9.9-whatever.tar.gz\n", "0".repeat(64)),
    );
    let bin = installed_copy(&env);
    let out = run_upgrade(&env, &bin, &release, &["--to", "v9.9.9"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no entry"));
    assert_eq!(fs::read(&bin).unwrap(), fs::read(ROY).unwrap());

    let release2 = fake_release(&env.home.join("release2"), "v9.9.9", "roy 9.9.9");
    let sums = fs::read_to_string(release2.join("SHA256SUMS")).unwrap();
    let asset = sums.split_whitespace().nth(1).unwrap();
    write(
        &release2.join("SHA256SUMS"),
        &format!("{}  {asset}\n", "0".repeat(64)),
    );
    let out = run_upgrade(&env, &bin, &release2, &["--to", "v9.9.9"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("checksum mismatch"));
    assert_eq!(fs::read(&bin).unwrap(), fs::read(ROY).unwrap());
}

#[test]
fn upgrade_rejects_binary_reporting_wrong_version() {
    let env = Env::new();
    let release = fake_release(&env.home.join("release"), "v9.9.9", "roy 0.0.1");
    let bin = installed_copy(&env);
    let out = run_upgrade(&env, &bin, &release, &["--to", "v9.9.9"]);
    assert!(!out.status.success());
    assert_eq!(fs::read(&bin).unwrap(), fs::read(ROY).unwrap());
}

#[test]
fn upgrade_reports_up_to_date() {
    let env = Env::new();
    let release = env.home.join("release");
    write(
        &release.join("latest.json"),
        &format!("{{\"tag_name\": \"v{}\"}}", env!("CARGO_PKG_VERSION")),
    );
    let bin = installed_copy(&env);
    let out = run_upgrade(&env, &bin, &release, &[]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("Already up to date"));
}

// ------------------------------------------------------ safety regressions

#[test]
fn symlinked_tool_directories_are_never_written_through_in_projects() {
    let env = Env::new();
    let outside = env.home.join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::create_dir_all(env.path(".claude")).unwrap();
    std::os::unix::fs::symlink(&outside, env.path(".claude/rules")).unwrap();
    let out = env.ok(&["add", "common"]);
    assert!(out.contains("CONFLICT") && out.contains("symlink"), "{out}");
    assert_eq!(
        fs::read_dir(&outside).unwrap().count(),
        0,
        "nothing written outside the repository"
    );
}

#[test]
fn unsafe_content_paths_are_rejected() {
    let env = Env::new().with_fixture_content();
    write(
        &env.content()
            .join("mobile/skills/debugging/a\\..\\escape.txt"),
        "x",
    );
    let err = env.fail(&["list"]);
    assert!(err.contains("content paths must be relative"), "{err}");
}

#[test]
fn explicit_tool_that_creates_configuration_does_not_widen_auto_selections() {
    let env = Env::new();
    fs::create_dir_all(env.path(".claude")).unwrap();
    env.ok(&["add", "android"]);
    env.ok(&["add", "ai/repository-exploration", "--tool", "codex"]);
    assert!(env
        .path(".agents/skills/repository-exploration/SKILL.md")
        .exists());
    env.ok(&["update"]);
    assert!(!env.path(".agents/skills/android-debugging").exists());
    let doctor = String::from_utf8_lossy(&env.roy(&["doctor"]).stdout).to_string();
    assert!(!doctor.contains("unsynchronized"), "{doctor}");
}

#[test]
fn content_missing_from_library_is_kept_not_pruned() {
    let env = Env::new().with_fixture_content();
    fs::create_dir_all(env.path(".claude")).unwrap();
    env.ok(&["add", "tools"]);
    let saved = env.home.parent().unwrap().join("tools-backup");
    fs::rename(env.content().join("tools"), &saved).unwrap();
    let out = env.ok(&["update"]);
    assert!(out.contains("no longer in the content library"), "{out}");
    assert!(env.path(".claude/skills/tools-plan/SKILL.md").exists());
    fs::rename(&saved, env.content().join("tools")).unwrap();
    assert!(env.ok(&["update"]).contains("up to date"));
}

// ------------------------------------------------------------ presentation

const BANNER_TOP: &str = "  ██████╗  ██████╗ ██╗   ██╗";

fn plain_roy(args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(ROY);
    cmd.args(args)
        .env_remove("NO_COLOR")
        .env_remove("CLICOLOR_FORCE");
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.output().unwrap()
}

#[test]
fn help_shows_banner_with_package_version() {
    for flag in ["--help", "-h"] {
        let out = plain_roy(&[flag], &[]);
        assert!(out.status.success());
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(stdout.starts_with(BANNER_TOP), "{stdout}");
        assert!(stdout.contains("\n  One toolkit. Any repo.\n"));
        assert!(stdout.contains(&format!("\n  v{}\n", env!("CARGO_PKG_VERSION"))));
        assert!(stdout.contains("Usage: roy"));
        assert!(!stdout.contains('\x1b'), "piped help must be plain");
    }
}

#[test]
fn bare_roy_shows_banner_and_usage_without_changing_exit_code() {
    let out = plain_roy(&[], &[]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.starts_with(BANNER_TOP), "{stderr}");
    assert!(stderr.contains("Usage: roy"));
}

#[test]
fn version_and_subcommand_help_have_no_banner() {
    let out = plain_roy(&["--version"], &[]);
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!("roy {}\n", env!("CARGO_PKG_VERSION"))
    );
    let out = plain_roy(&["add", "--help"], &[]);
    assert!(!String::from_utf8_lossy(&out.stdout).contains('█'));
}

#[test]
fn banner_gradient_only_when_color_is_allowed() {
    let forced = plain_roy(&["--help"], &[("CLICOLOR_FORCE", "1")]);
    let stdout = String::from_utf8_lossy(&forced.stdout);
    assert!(stdout.contains("\x1b[38;5;51m██████╗"), "{stdout}");
    assert!(stdout.contains("\x1b[38;5;135m╚═╝"));
    let disabled = plain_roy(&["--help"], &[("CLICOLOR_FORCE", "1"), ("NO_COLOR", "1")]);
    assert!(!String::from_utf8_lossy(&disabled.stdout).contains('\x1b'));
}

#[test]
fn redirected_commands_print_plain_output_in_every_mode() {
    let env = Env::new().with_fixture_content();
    fs::create_dir_all(env.path(".claude")).unwrap();
    let run = |args: &[&str]| {
        let out = env.roy(args);
        assert!(out.status.success(), "{args:?}");
        assert!(out.stderr.is_empty(), "{args:?}");
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        for marker in ["\x1b", "◇", "◆", "✓", "✗", "Detecting AI tools"] {
            assert!(
                !stdout.contains(marker),
                "{args:?} printed {marker:?}:\n{stdout}"
            );
        }
        stdout
    };
    run(&["add", "mobile", "--no-animated"]);
    for cmd in [&["add", "mobile"][..], &["sync"], &["update"]] {
        let baseline = run(cmd);
        for flag in ["--quiet", "-q", "--no-animated"] {
            let args: Vec<&str> = cmd.iter().copied().chain([flag]).collect();
            assert_eq!(run(&args), baseline, "{args:?}");
        }
    }
}

#[test]
fn redirected_errors_stay_plain() {
    let env = Env::new();
    let out = env.roy(&["add", "nope"]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.starts_with("error: unknown category"), "{stderr}");
    assert!(!stderr.contains('\x1b') && !stderr.contains('✗'));
    assert!(out.stdout.is_empty());
}
