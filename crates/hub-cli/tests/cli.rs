use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Tmp(PathBuf);

impl Tmp {
    fn new(tag: &str) -> Self {
        let p = std::env::temp_dir().join(format!("hubcli{}_{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_skillhub")
}

fn run(home: &Path, args: &[&str]) -> Output {
    Command::new(bin())
        .arg("--home")
        .arg(home)
        .args(args)
        .output()
        .unwrap()
}

fn ok(home: &Path, args: &[&str]) -> String {
    let out = run(home, args);
    assert!(
        out.status.success(),
        "command {:?} failed:\nstdout: {}\nstderr: {}",
        args,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn make_skill(dir: &Path, name: &str, body: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    fs::write(
        dir.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: demo skill\ntriggers: [demo]\n---\n{body}\n"),
    )
    .unwrap();
    dir.to_path_buf()
}

fn fixture_home(tag: &str) -> Tmp {
    let home = Tmp::new(tag);
    let body = "same body";
    make_skill(&home.path().join(".claude/skills/alpha"), "alpha", body);
    make_skill(&home.path().join(".agents/skills/alpha"), "alpha", body);
    fs::create_dir_all(home.path().join(".claude/plugins/cache")).unwrap();
    fs::write(
        home.path().join(".claude/plugins/installed_plugins.json"),
        r#"{"plugins":{}}"#,
    )
    .unwrap();
    home
}

fn undo_id(stdout: &str) -> String {
    stdout
        .lines()
        .find_map(|line| line.split("skillhub undo ").nth(1))
        .map(|id| {
            id.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-')
                .to_string()
        })
        .expect("no undo id in output")
}

#[test]
fn version_flag_prints_the_package_version() {
    let out = Command::new(bin()).arg("--version").output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.starts_with("skillhub "), "{text}");
    assert!(text.contains(env!("CARGO_PKG_VERSION")), "{text}");
}

#[test]
fn map_reports_skills_as_json() {
    let home = fixture_home("map");
    let stdout = ok(home.path(), &["map", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(json["skills"].as_array().unwrap().len(), 2);
    assert_eq!(json["checks"].as_array().unwrap().len(), 7);
}

#[test]
fn map_html_writes_a_self_contained_file() {
    let home = fixture_home("html");
    let out = home.path().join("report.html");
    let stdout = ok(
        home.path(),
        &["map", "--html", "--out", out.to_str().unwrap()],
    );
    assert!(stdout.contains("report.html"));
    let html = fs::read_to_string(&out).unwrap();
    assert!(html.contains("alpha"));
    assert!(html.starts_with("<!doctype html>"));
}

#[test]
fn publish_install_and_unpublish_roundtrip() {
    let home = fixture_home("publish");
    let src = home.path().join("src/alpha");
    make_skill(&src, "alpha", "same body");

    ok(
        home.path(),
        &["publish", src.to_str().unwrap(), "--version", "0.1.0"],
    );
    let packages = ok(home.path(), &["packages", "--json"]);
    assert!(packages.contains("\"alpha\""));

    ok(
        home.path(),
        &["install", "alpha", "--to", "agents", "--force"],
    );
    assert!(home.path().join(".agents/skills/alpha/SKILL.md").is_file());

    ok(home.path(), &["unpublish", "alpha", "--version", "0.1.0"]);
    let packages = ok(home.path(), &["packages", "--json"]);
    assert_eq!(packages.trim(), "[]");
    assert!(home.path().join(".agents/skills/alpha/SKILL.md").is_file());
}

#[cfg(unix)]
#[test]
fn reconcile_link_applies_and_undo_restores() {
    let home = fixture_home("link");
    let agents_link = home.path().join(".agents/skills/alpha");

    let dry = ok(
        home.path(),
        &[
            "reconcile",
            "link",
            "alpha",
            "--from",
            "claude-personal",
            "--dry-run",
        ],
    );
    assert!(dry.contains("dry run"), "{dry}");
    assert!(!fs::symlink_metadata(&agents_link)
        .unwrap()
        .file_type()
        .is_symlink());

    let applied = ok(
        home.path(),
        &["reconcile", "link", "alpha", "--from", "claude-personal"],
    );
    let id = undo_id(&applied);
    assert!(fs::symlink_metadata(&agents_link)
        .unwrap()
        .file_type()
        .is_symlink());

    ok(home.path(), &["undo", &id]);
    assert!(!fs::symlink_metadata(&agents_link)
        .unwrap()
        .file_type()
        .is_symlink());
    assert!(agents_link.join("SKILL.md").is_file());
}

#[test]
fn sync_doc_previews_syncs_marks_and_undoes() {
    let home = fixture_home("doc");
    let repo = home.path().join("repo");
    fs::create_dir_all(&repo).unwrap();
    fs::write(repo.join("AGENTS.md"), "# Agents\none\n").unwrap();
    fs::write(repo.join("CLAUDE.md"), "# Claude\ntwo\n").unwrap();

    let repo_arg = repo.to_str().unwrap();
    let preview = ok(
        home.path(),
        &[
            "reconcile",
            "sync-doc",
            repo_arg,
            "--truth",
            "AGENTS.md",
            "--dry-run",
        ],
    );
    assert!(preview.contains("differ"), "{preview}");

    let applied = ok(
        home.path(),
        &[
            "reconcile",
            "sync-doc",
            repo_arg,
            "--truth",
            "AGENTS.md",
            "--yes",
        ],
    );
    let id = undo_id(&applied);
    assert_eq!(
        fs::read_to_string(repo.join("CLAUDE.md")).unwrap(),
        fs::read_to_string(repo.join("AGENTS.md")).unwrap()
    );

    ok(home.path(), &["undo", &id]);
    assert_eq!(
        fs::read_to_string(repo.join("CLAUDE.md")).unwrap(),
        "# Claude\ntwo\n"
    );

    fs::create_dir_all(home.path().join(".skill-hub")).unwrap();
    fs::write(
        home.path().join(".skill-hub/config.toml"),
        format!("projects = ['{}']\n", repo.display()),
    )
    .unwrap();
    ok(
        home.path(),
        &[
            "reconcile",
            "sync-doc",
            repo_arg,
            "--mark-diverged",
            "intentional",
        ],
    );
    let doctor = ok(home.path(), &["doctor", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&doctor).unwrap();
    let drift = json["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["check_id"] == "doc_drift")
        .unwrap();
    assert!(drift["items"].as_array().unwrap().is_empty());

    ok(
        home.path(),
        &["reconcile", "sync-doc", repo_arg, "--unmark"],
    );
}

#[test]
fn compile_skills_and_rules_write_the_target_files() {
    let home = fixture_home("compile");
    let src = home.path().join(".claude/skills/alpha");
    let stdout = ok(
        home.path(),
        &[
            "compile",
            "skills",
            src.to_str().unwrap(),
            "--to",
            "cline,cursor",
        ],
    );
    assert!(stdout.contains(".cline/skills/alpha"));
    assert!(home.path().join(".cline/skills/alpha/SKILL.md").is_file());
    assert!(home.path().join(".cursor/skills/alpha/SKILL.md").is_file());

    let repo = home.path().join("repo");
    fs::create_dir_all(&repo).unwrap();
    let rules = home.path().join("rules.md");
    fs::write(&rules, "# House rules\n## Style\nuse two spaces\n").unwrap();
    ok(
        home.path(),
        &[
            "compile",
            "rules",
            "--project",
            repo.to_str().unwrap(),
            rules.to_str().unwrap(),
            "--to",
            "windsurf",
            "--name",
            "house",
        ],
    );
    let written = fs::read_to_string(repo.join(".windsurf/rules/house.md")).unwrap();
    assert!(written.contains("trigger: manual"));
    assert!(written.contains("use two spaces"));
}

#[test]
fn marketplace_generates_a_manifest_from_the_registry() {
    let home = fixture_home("market");
    let src = home.path().join(".claude/skills/alpha");
    ok(
        home.path(),
        &["publish", src.to_str().unwrap(), "--version", "0.1.0"],
    );
    let out = home.path().join("market");
    let stdout = ok(
        home.path(),
        &[
            "marketplace",
            "--out",
            out.to_str().unwrap(),
            "--name",
            "test-market",
        ],
    );
    assert!(stdout.contains("marketplace.json"));

    let manifest: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(out.join(".claude-plugin/marketplace.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(manifest["name"], "test-market");
    assert_eq!(manifest["plugins"][0]["name"], "alpha");
    assert_eq!(manifest["plugins"][0]["source"], "./plugins/alpha");
    assert!(out.join("plugins/alpha/SKILL.md").is_file());
}
