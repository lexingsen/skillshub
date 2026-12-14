use crate::registry::Registry;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RemotePackage {
    pub name: String,
    pub version: String,
    pub description: String,
    pub kind: String,
    pub url: String,
    pub subpath: Option<String>,
    pub sha: Option<String>,
}

/// Parse a Claude Code `marketplace.json` payload into installable packages.
pub fn parse_marketplace(json: &str) -> Result<Vec<RemotePackage>, String> {
    parse_marketplace_with_base(json, None)
}

/// Parse a marketplace payload, resolving relative string sources (`"./"`,
/// `"./plugins/foo"`, ...) against the git url of the repo hosting the
/// marketplace. Without a base repo such plugins cannot be resolved and are
/// skipped.
pub fn parse_marketplace_with_base(
    json: &str,
    base_repo: Option<&str>,
) -> Result<Vec<RemotePackage>, String> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let plugins = value
        .get("plugins")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "marketplace has no plugins array".to_string())?;

    let mut out = Vec::new();
    for plugin in plugins {
        let Some(name) = plugin.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(source) = plugin.get("source") else {
            continue;
        };

        // `"source": "./plugins/foo"` places the plugin inside the marketplace repo.
        let (kind, url, subpath, sha) = if let Some(raw_path) = source.as_str() {
            let Some(base) = base_repo else { continue };
            (
                "path".to_string(),
                base.to_string(),
                normalize_repo_path(raw_path),
                None,
            )
        } else {
            let Some(kind) = source.get("source").and_then(|v| v.as_str()) else {
                continue;
            };
            if kind == "github" {
                let Some(repo) = source.get("repo").and_then(|v| v.as_str()) else {
                    continue;
                };
                (
                    kind.to_string(),
                    format!("https://github.com/{repo}.git"),
                    None,
                    source
                        .get("sha")
                        .and_then(|v| v.as_str())
                        .map(str::to_string),
                )
            } else {
                let Some(url) = source.get("url").and_then(|v| v.as_str()) else {
                    continue;
                };
                (
                    kind.to_string(),
                    url.to_string(),
                    source
                        .get("path")
                        .and_then(|v| v.as_str())
                        .map(str::to_string),
                    source
                        .get("sha")
                        .and_then(|v| v.as_str())
                        .map(str::to_string),
                )
            }
        };

        out.push(RemotePackage {
            name: name.to_string(),
            version: plugin
                .get("version")
                .and_then(|v| v.as_str())
                .unwrap_or("0.0.0")
                .to_string(),
            description: plugin
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            kind,
            url,
            subpath,
            sha,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// Strip the leading `./` from a marketplace-relative path. `None` means the
/// repo root itself.
fn normalize_repo_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let stripped = trimmed.strip_prefix("./").unwrap_or(trimmed);
    if stripped.is_empty() || stripped == "." {
        None
    } else {
        Some(stripped.to_string())
    }
}

/// Derive the git url of the repo hosting a marketplace when it is served from
/// `raw.githubusercontent.com`. Other hosts (including the internal one) are
/// not resolvable this way.
pub fn derive_repo_from_marketplace_url(url: &str) -> Option<String> {
    const PREFIX: &str = "https://raw.githubusercontent.com/";
    let path = url.strip_prefix(PREFIX)?;
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let segments: Vec<&str> = path.split('/').collect();
    let n = segments.len();
    if n < 5 {
        return None;
    }
    if segments[n - 1] != "marketplace.json" || segments[n - 2] != ".claude-plugin" {
        return None;
    }
    let owner = segments[0];
    let repo = segments[1];
    if owner.is_empty() || repo.is_empty() || segments[2].is_empty() {
        return None;
    }
    Some(format!("https://github.com/{owner}/{repo}.git"))
}

#[derive(Debug, Clone, Default)]
pub struct FetchOptions {
    pub timeout_secs: Option<u64>,
    pub proxy: Option<String>,
}

pub fn fetch_marketplace(url: &str) -> Result<Vec<RemotePackage>, String> {
    fetch_marketplace_with(url, &FetchOptions::default())
}

pub fn fetch_marketplace_with(
    url: &str,
    opts: &FetchOptions,
) -> Result<Vec<RemotePackage>, String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("only http(s) marketplace URLs are supported".into());
    }
    // curl first: on corporate networks it honours system proxy settings and
    // IPv4 fallback in ways the embedded HTTP client does not.
    let body = fetch_with_curl(url, opts).or_else(|curl_err| {
        fetch_with_ureq(url, opts).map_err(|ureq_err| format!("{curl_err}; fallback: {ureq_err}"))
    })?;
    parse_marketplace_with_base(&body, derive_repo_from_marketplace_url(url).as_deref())
}

fn fetch_with_curl(url: &str, opts: &FetchOptions) -> Result<String, String> {
    let timeout = opts.timeout_secs.unwrap_or(30).to_string();
    let mut command = Command::new("curl");
    command.args(["-sL", "--max-time", &timeout, "-A", "skill-hub/0.1"]);
    if let Some(proxy) = &opts.proxy {
        command.arg("--proxy").arg(proxy);
    }
    command.arg(url);
    let output = command
        .output()
        .map_err(|e| format!("curl not available: {e}"))?;
    if !output.status.success() {
        return Err(format!("curl exited with {}", output.status));
    }
    let body = String::from_utf8_lossy(&output.stdout).to_string();
    if body.trim().is_empty() {
        return Err("curl returned an empty body".into());
    }
    Ok(body)
}

fn fetch_with_ureq(url: &str, opts: &FetchOptions) -> Result<String, String> {
    let timeout = std::time::Duration::from_secs(opts.timeout_secs.unwrap_or(30));
    let mut builder = ureq::AgentBuilder::new().timeout(timeout);
    if let Some(proxy) = &opts.proxy {
        let proxy = ureq::Proxy::new(proxy).map_err(|e| e.to_string())?;
        builder = builder.proxy(proxy);
    }
    let agent = builder.build();
    let mut last_error = String::new();
    for _ in 0..2 {
        match agent.get(url).set("User-Agent", "skill-hub/0.1").call() {
            Ok(response) => match response.into_string() {
                Ok(body) => return Ok(body),
                Err(e) => last_error = format!("read {url}: {e}"),
            },
            Err(e) => last_error = format!("fetch {url}: {e}"),
        }
    }
    Err(last_error)
}

/// Clone a git source into a temp dir and return the directory holding the skill(s).
fn clone_source(pkg: &RemotePackage, scratch: &Path) -> Result<Vec<PathBuf>, String> {
    if !(pkg.url.starts_with("https://")
        || pkg.url.starts_with("http://")
        || pkg.url.starts_with("git@")
        || pkg.url.starts_with("file://")
        || Path::new(&pkg.url).is_absolute())
    {
        return Err(format!("refusing to clone unsupported url: {}", pkg.url));
    }
    let clone_dir = scratch.join("repo");
    let _ = std::fs::remove_dir_all(&clone_dir);

    let status = Command::new("git")
        .args(["clone", "--quiet", "--depth", "1", &pkg.url])
        .arg(&clone_dir)
        .status()
        .map_err(|e| format!("git not available: {e}"))?;
    if !status.success() {
        return Err(format!("git clone failed for {}", pkg.url));
    }

    if let Some(sha) = &pkg.sha {
        let _ = Command::new("git")
            .arg("-C")
            .arg(&clone_dir)
            .args(["fetch", "--quiet", "--depth", "1", "origin", sha])
            .status();
        let checkout = Command::new("git")
            .arg("-C")
            .arg(&clone_dir)
            .args(["checkout", "--quiet", sha])
            .status();
        if !matches!(checkout, Ok(s) if s.success()) {
            // Fall back to whatever HEAD the clone produced rather than failing outright.
            eprintln!("warning: could not checkout {sha}, using HEAD");
        }
    }

    let base = match &pkg.subpath {
        Some(p) => clone_dir.join(p.trim_start_matches("./")),
        None => clone_dir.clone(),
    };
    if !base.is_dir() {
        return Err(format!("subpath not found in repo: {}", base.display()));
    }

    if base.join("SKILL.md").is_file() {
        return Ok(vec![base]);
    }
    let mut found = Vec::new();
    for entry in walkdir::WalkDir::new(&base)
        .max_depth(4)
        .into_iter()
        .filter_map(Result::ok)
    {
        if entry.file_name() == "SKILL.md" && entry.file_type().is_file() {
            if let Some(parent) = entry.path().parent() {
                found.push(parent.to_path_buf());
            }
        }
    }
    found.sort();
    found.dedup();
    if found.is_empty() {
        return Err(format!("no SKILL.md under {}", base.display()));
    }
    Ok(found)
}

/// Clone, publish into the registry, then install into the given target directories.
pub fn install_remote(
    pkg: &RemotePackage,
    registry: &Registry,
    targets: &[(String, PathBuf)],
) -> Result<Vec<PathBuf>, String> {
    let scratch =
        std::env::temp_dir().join(format!("hubremote-{}-{}", std::process::id(), pkg.name));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).map_err(|e| e.to_string())?;

    let result = (|| {
        let dirs = clone_source(pkg, &scratch)?;
        let mut installed = Vec::new();
        for dir in dirs {
            let name = dir
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| pkg.name.clone());
            registry.publish_dir(&dir, Some(&name), &pkg.version, "remote")?;
            registry.set_origin(&name, "remote")?;
            for (_, target) in targets {
                installed.push(registry.install(&name, Some(&pkg.version), target, false)?);
            }
        }
        Ok(installed)
    })();

    let _ = std::fs::remove_dir_all(&scratch);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r#"{
      "name": "demo-market",
      "plugins": [
        {"name":"alpha","version":"1.2.3","description":"first",
         "source":{"source":"url","url":"https://git.example/alpha.git","sha":"abc"}},
        {"name":"beta","version":"2026.01.01","description":"second",
         "source":{"source":"git-subdir","url":"https://git.example/mono.git","path":"./skills/beta","sha":"def"}},
        {"name":"gamma","source":{"source":"github","repo":"owner/repo"}}
      ]
    }"#;

    const BASE_REPO: &str = "https://github.com/anthropics/skills.git";

    fn with_base(json: &str) -> Vec<RemotePackage> {
        parse_marketplace_with_base(json, Some(BASE_REPO)).unwrap()
    }

    #[test]
    fn parses_url_subdir_and_github_sources() {
        let pkgs = parse_marketplace(FIXTURE).unwrap();
        assert_eq!(pkgs.len(), 3);
        assert_eq!(pkgs[0].name, "alpha");
        assert_eq!(pkgs[0].kind, "url");
        assert_eq!(pkgs[0].sha.as_deref(), Some("abc"));
        assert_eq!(pkgs[1].name, "beta");
        assert_eq!(pkgs[1].subpath.as_deref(), Some("./skills/beta"));
        assert_eq!(pkgs[2].name, "gamma");
        assert_eq!(pkgs[2].kind, "github");
        assert_eq!(pkgs[2].url, "https://github.com/owner/repo.git");
        assert_eq!(pkgs[2].subpath, None);
    }

    #[test]
    fn github_source_parses_to_git_url() {
        let json = r#"{"plugins":[{"name":"cc","source":{"source":"github","repo":"samber/cc"}}]}"#;
        let pkgs = parse_marketplace(json).unwrap();
        assert_eq!(pkgs.len(), 1);
        assert_eq!(pkgs[0].kind, "github");
        assert_eq!(pkgs[0].url, "https://github.com/samber/cc.git");
    }

    #[test]
    fn relative_string_source_resolves_against_base_repo() {
        let json = r#"{"plugins":[{"name":"foo","source":"./plugins/foo"}]}"#;
        let pkgs = with_base(json);
        assert_eq!(pkgs.len(), 1);
        assert_eq!(pkgs[0].kind, "path");
        assert_eq!(pkgs[0].url, BASE_REPO);
        assert_eq!(pkgs[0].subpath.as_deref(), Some("plugins/foo"));
    }

    #[test]
    fn dot_slash_string_source_means_repo_root() {
        for source in ["./", "."] {
            let json = format!(r#"{{"plugins":[{{"name":"root","source":"{source}"}}]}}"#);
            let pkgs = with_base(&json);
            assert_eq!(pkgs.len(), 1);
            assert_eq!(pkgs[0].kind, "path");
            assert_eq!(pkgs[0].url, BASE_REPO);
            assert_eq!(pkgs[0].subpath, None);
        }
    }

    #[test]
    fn string_source_without_base_is_skipped() {
        let json = r#"{"plugins":[
            {"name":"foo","source":"./plugins/foo"},
            {"name":"bar","source":{"source":"url","url":"https://git.example/bar.git"}}
        ]}"#;
        let pkgs = parse_marketplace(json).unwrap();
        assert_eq!(pkgs.len(), 1);
        assert_eq!(pkgs[0].name, "bar");
    }

    #[test]
    fn derives_repo_from_raw_github_marketplace_url() {
        assert_eq!(
            derive_repo_from_marketplace_url(
                "https://raw.githubusercontent.com/anthropics/skills/main/.claude-plugin/marketplace.json"
            )
            .as_deref(),
            Some("https://github.com/anthropics/skills.git")
        );
        assert_eq!(
            derive_repo_from_marketplace_url(
                "https://raw.githubusercontent.com/owner/repo/feature/x/.claude-plugin/marketplace.json"
            )
            .as_deref(),
            Some("https://github.com/owner/repo.git")
        );
    }

    #[test]
    fn derive_repo_returns_none_for_non_github_urls() {
        assert_eq!(
            derive_repo_from_marketplace_url(
                "https://gitlab.com/o/r/-/raw/main/.claude-plugin/marketplace.json"
            ),
            None
        );
        assert_eq!(
            derive_repo_from_marketplace_url("https://example.com/marketplace.json"),
            None
        );
        assert_eq!(
            derive_repo_from_marketplace_url(
                "https://raw.githubusercontent.com/owner/repo/main/other.json"
            ),
            None
        );
    }

    #[test]
    fn missing_plugins_array_is_an_error() {
        assert!(parse_marketplace("{}").is_err());
    }

    #[test]
    fn install_from_a_local_git_repo() {
        let scratch = std::env::temp_dir().join(format!("hubremote-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        let repo = scratch.join("repo");
        let skill = repo.join("skills/demo");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(
            skill.join("SKILL.md"),
            "---\nname: demo\ndescription: demo skill\n---\nbody\n",
        )
        .unwrap();
        let git = |args: &[&str]| {
            Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(args)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        };
        Command::new("git")
            .args(["init", "--quiet"])
            .arg(&repo)
            .status()
            .unwrap();
        assert!(git(&["add", "."]));
        assert!(git(&[
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "commit",
            "-qm",
            "init"
        ]));

        let home = scratch.join("home");
        let registry = Registry::at(&home);
        let repo_url = {
            let s = repo.display().to_string().replace('\\', "/");
            if s.starts_with('/') {
                format!("file://{s}")
            } else {
                format!("file:///{s}")
            }
        };
        let pkg = RemotePackage {
            name: "demo".into(),
            version: "0.1.0".into(),
            description: String::new(),
            kind: "url".into(),
            url: repo_url,
            subpath: None,
            sha: None,
        };
        let target = home.join(".agents/skills");
        let installed = install_remote(&pkg, &registry, &[("agents".into(), target)]).unwrap();
        assert_eq!(installed.len(), 1);
        assert!(installed[0].join("SKILL.md").is_file());
        assert!(registry.get("demo").is_some());
        let _ = std::fs::remove_dir_all(&scratch);
    }

    #[test]
    fn unsupported_url_scheme_is_refused() {
        let home = std::env::temp_dir().join(format!("hubremote-bad-{}", std::process::id()));
        let registry = Registry::at(&home);
        let pkg = RemotePackage {
            name: "x".into(),
            version: "1".into(),
            description: String::new(),
            kind: "url".into(),
            url: "ssh://evil".into(),
            subpath: None,
            sha: None,
        };
        assert!(install_remote(&pkg, &registry, &[]).is_err());
        let _ = std::fs::remove_dir_all(&home);
    }
}
