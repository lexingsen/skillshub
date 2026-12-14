use serde::Deserialize;
use std::path::{Path, PathBuf};

/// `~/.skill-hub/config.toml`. Every field is optional; missing means "use the default".
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Port for `skillhub serve`.
    pub port: Option<u16>,
    /// Extra directories to scan for skills (in addition to the standard ones).
    pub sources: Vec<String>,
    /// Directories whose subprojects are checked for AGENTS.md / CLAUDE.md drift.
    pub projects: Vec<String>,
    /// Default install targets for `skillhub install` when `--to` is omitted.
    pub targets: Vec<String>,
    /// Context window used by the listing-budget check (default 200000).
    pub listing_budget_tokens: Option<usize>,
    /// Fraction of the context window reserved for skill descriptions (default 0.01).
    pub listing_budget_fraction: Option<f64>,
    /// Timeout for fetching marketplaces, in seconds (default 30).
    pub http_timeout_secs: Option<u64>,
    /// Proxy for marketplace fetches, e.g. http://127.0.0.1:7890.
    pub http_proxy: Option<String>,
    /// Re-sync enabled marketplaces every N minutes. 0 or absent disables it.
    pub sync_interval_minutes: Option<u64>,
}

impl Config {
    pub fn path(home: &Path) -> PathBuf {
        home.join(".skill-hub/config.toml")
    }

    /// Missing file or invalid TOML yields defaults rather than an error: a broken
    /// config should never make the tool unusable.
    pub fn load(home: &Path) -> Self {
        std::fs::read_to_string(Self::path(home))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }
}

/// Expand a leading `~/` (or `~\` on Windows) against the given home directory.
pub fn expand_tilde(value: &str, home: &Path) -> PathBuf {
    if let Some(rest) = value
        .strip_prefix("~/")
        .or_else(|| value.strip_prefix("~\\"))
    {
        home.join(rest)
    } else if value == "~" {
        home.to_path_buf()
    } else {
        PathBuf::from(value)
    }
}

/// Resolve the user's home directory: `$HOME`, then `%USERPROFILE%` on Windows.
pub fn home_dir() -> PathBuf {
    if let Some(h) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(h);
    }
    #[cfg(windows)]
    {
        if let Some(h) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
            return PathBuf::from(h);
        }
        if let (Some(drive), Some(path)) =
            (std::env::var_os("HOMEDRIVE"), std::env::var_os("HOMEPATH"))
        {
            let mut home = PathBuf::from(drive);
            home.push(path);
            if !home.as_os_str().is_empty() {
                return home;
            }
        }
    }
    PathBuf::from(".")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("hubcfg{}_{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn parses_all_fields() {
        let cfg = Config::parse(
            r#"
port = 8080
sources = ["~/work/skills", "/opt/skills"]
projects = ["~/code"]
targets = ["agents", "claude"]
listing_budget_tokens = 128000
listing_budget_fraction = 0.02
http_timeout_secs = 10
http_proxy = "http://127.0.0.1:7890"
sync_interval_minutes = 30
"#,
        )
        .unwrap();
        assert_eq!(cfg.port, Some(8080));
        assert_eq!(cfg.sources, vec!["~/work/skills", "/opt/skills"]);
        assert_eq!(cfg.projects, vec!["~/code"]);
        assert_eq!(cfg.targets, vec!["agents", "claude"]);
        assert_eq!(cfg.listing_budget_tokens, Some(128000));
        assert_eq!(cfg.listing_budget_fraction, Some(0.02));
        assert_eq!(cfg.http_timeout_secs, Some(10));
        assert_eq!(cfg.http_proxy.as_deref(), Some("http://127.0.0.1:7890"));
        assert_eq!(cfg.sync_interval_minutes, Some(30));
    }

    #[test]
    fn unknown_key_is_rejected() {
        assert!(Config::parse("porrt = 1").is_err());
    }

    #[test]
    fn missing_file_yields_defaults() {
        let t = tmp("missing");
        assert_eq!(Config::load(&t), Config::default());
        std::fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn broken_file_yields_defaults() {
        let t = tmp("broken");
        std::fs::create_dir_all(t.join(".skill-hub")).unwrap();
        std::fs::write(t.join(".skill-hub/config.toml"), "port = ").unwrap();
        assert_eq!(Config::load(&t), Config::default());
        std::fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn expands_leading_tilde_only() {
        let home = Path::new("/home/u");
        assert_eq!(expand_tilde("~/a/b", home), PathBuf::from("/home/u/a/b"));
        assert_eq!(expand_tilde("~", home), PathBuf::from("/home/u"));
        assert_eq!(expand_tilde("/abs/x", home), PathBuf::from("/abs/x"));
        assert_eq!(expand_tilde("rel/x", home), PathBuf::from("rel/x"));
    }
}
