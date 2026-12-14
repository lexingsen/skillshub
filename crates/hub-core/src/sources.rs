use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SourceEntry {
    pub id: String,
    pub name: String,
    pub url: String,
    pub enabled: bool,
    #[serde(default)]
    pub last_sync: Option<String>,
    #[serde(default)]
    pub package_count: Option<usize>,
}

pub struct SourceStore {
    path: PathBuf,
}

impl SourceStore {
    pub fn at(home: &Path) -> Self {
        SourceStore {
            path: home.join(".skill-hub/sources.json"),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> Vec<SourceEntry> {
        std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, list: &[SourceEntry]) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
        std::fs::write(&self.path, text).map_err(|e| e.to_string())
    }

    pub fn add(&self, url: &str, name: Option<&str>) -> Result<SourceEntry, String> {
        let input = url.trim();
        // Accept the `owner/repo` shorthand used by Claude Code and expand it to
        // the raw GitHub marketplace url.
        let (url, shorthand_repo) = if input.starts_with("http://") || input.starts_with("https://")
        {
            (input.to_string(), None)
        } else if let Some((owner, repo)) = owner_repo_parts(input) {
            (
                format!(
                    "https://raw.githubusercontent.com/{owner}/{repo}/HEAD/.claude-plugin/marketplace.json"
                ),
                Some(repo),
            )
        } else {
            return Err("only http(s) marketplace urls are supported".into());
        };
        let id = match name {
            Some(n) if !n.is_empty() => slug(n),
            _ => match shorthand_repo {
                Some(repo) => slug(repo),
                None => slug(
                    url.trim_end_matches('/')
                        .rsplit('/')
                        .next()
                        .unwrap_or("source"),
                ),
            },
        };
        if id.is_empty() {
            return Err("cannot derive an id from that url".into());
        }
        let mut list = self.load();
        if list.iter().any(|s| s.id == id) {
            return Err(format!("source `{id}` already exists"));
        }
        let entry = SourceEntry {
            id,
            name: name.map(str::to_string).unwrap_or_else(|| url.to_string()),
            url,
            enabled: true,
            last_sync: None,
            package_count: None,
        };
        list.push(entry.clone());
        self.save(&list)?;
        Ok(entry)
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        let mut list = self.load();
        let before = list.len();
        list.retain(|s| s.id != id);
        if list.len() == before {
            return Err(format!("source `{id}` not found"));
        }
        self.save(&list)
    }

    pub fn toggle(&self, id: &str, enabled: bool) -> Result<(), String> {
        let mut list = self.load();
        let Some(entry) = list.iter_mut().find(|s| s.id == id) else {
            return Err(format!("source `{id}` not found"));
        };
        entry.enabled = enabled;
        self.save(&list)
    }

    pub fn record_sync(&self, id: &str, when: &str, count: usize) -> Result<(), String> {
        let mut list = self.load();
        let Some(entry) = list.iter_mut().find(|s| s.id == id) else {
            return Err(format!("source `{id}` not found"));
        };
        entry.last_sync = Some(when.to_string());
        entry.package_count = Some(count);
        self.save(&list)
    }

    /// First run: adopt the url-type marketplaces already configured for Claude Code.
    pub fn seed_from_claude_settings(&self, settings: &Path) -> Result<usize, String> {
        if self.path.exists() {
            return Ok(0);
        }
        let text = std::fs::read_to_string(settings).map_err(|e| e.to_string())?;
        let value: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let Some(map) = value
            .get("extraKnownMarketplaces")
            .and_then(|v| v.as_object())
        else {
            return Ok(0);
        };
        let mut list = Vec::new();
        for (id, entry) in map {
            let Some(url) = entry
                .get("source")
                .and_then(|s| s.get("url"))
                .and_then(|v| v.as_str())
            else {
                continue;
            };
            list.push(SourceEntry {
                id: id.clone(),
                name: id.clone(),
                url: url.to_string(),
                enabled: true,
                last_sync: None,
                package_count: None,
            });
        }
        if list.is_empty() {
            return Ok(0);
        }
        let n = list.len();
        self.save(&list)?;
        Ok(n)
    }
}

fn slug(input: &str) -> String {
    input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_lowercase()
}

/// Match a bare `owner/repo` shorthand (no scheme, exactly one slash).
fn owner_repo_parts(input: &str) -> Option<(&str, &str)> {
    let (owner, repo) = input.split_once('/')?;
    if owner.is_empty() || repo.is_empty() || repo.contains('/') {
        return None;
    }
    let valid = |s: &str| {
        s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    };
    if valid(owner) && valid(repo) {
        Some((owner, repo))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("hubsources{}_{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn add_persists_and_loads_back() {
        let t = tmp("add");
        let store = SourceStore::at(&t);
        let e = store
            .add("https://example.com/marketplace.json", Some("demo"))
            .unwrap();
        assert_eq!(e.id, "demo");
        let list = store.load();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].url, "https://example.com/marketplace.json");
        assert!(list[0].enabled);
        std::fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn duplicate_id_is_rejected() {
        let t = tmp("dup");
        let store = SourceStore::at(&t);
        store.add("https://a.example/m.json", Some("same")).unwrap();
        assert!(store.add("https://b.example/m.json", Some("same")).is_err());
        std::fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn non_http_url_is_rejected() {
        let t = tmp("bad");
        let store = SourceStore::at(&t);
        assert!(store.add("file:///etc/passwd", Some("bad")).is_err());
        std::fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn owner_repo_shorthand_expands_to_raw_github_url() {
        let t = tmp("shorthand");
        let store = SourceStore::at(&t);
        let e = store.add("samber/cc", None).unwrap();
        let expected =
            "https://raw.githubusercontent.com/samber/cc/HEAD/.claude-plugin/marketplace.json";
        assert_eq!(e.url, expected);
        assert_eq!(store.load()[0].url, expected);
        std::fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn owner_repo_shorthand_keeps_explicit_name() {
        let t = tmp("shorthand-name");
        let store = SourceStore::at(&t);
        let e = store
            .add("deanpeters/Product-Manager-Skills", Some("pm skills"))
            .unwrap();
        assert_eq!(e.id, "pm-skills");
        assert!(e
            .url
            .starts_with("https://raw.githubusercontent.com/deanpeters/"));
        std::fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn toggle_and_remove() {
        let t = tmp("toggle");
        let store = SourceStore::at(&t);
        store.add("https://a.example/m.json", Some("s")).unwrap();
        store.toggle("s", false).unwrap();
        assert!(!store.load()[0].enabled);
        store.remove("s").unwrap();
        assert!(store.load().is_empty());
        assert!(store.remove("s").is_err());
        std::fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn record_sync_updates_counters() {
        let t = tmp("sync");
        let store = SourceStore::at(&t);
        store.add("https://a.example/m.json", Some("s")).unwrap();
        store.record_sync("s", "2026-12-14", 92).unwrap();
        let e = &store.load()[0];
        assert_eq!(e.last_sync.as_deref(), Some("2026-12-14"));
        assert_eq!(e.package_count, Some(92));
        std::fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn seeds_url_marketplaces_from_claude_settings_once() {
        let t = tmp("seed");
        let settings = t.join("settings.json");
        std::fs::write(
            &settings,
            r#"{
          "extraKnownMarketplaces": {
            "internal": {"source": {"source": "url", "url": "https://intra.example/m.json"}},
            "github-one": {"source": {"source": "github", "repo": "o/r"}}
          }
        }"#,
        )
        .unwrap();
        let store = SourceStore::at(&t);
        assert_eq!(store.seed_from_claude_settings(&settings).unwrap(), 1);
        assert_eq!(store.load().len(), 1);
        assert_eq!(store.load()[0].id, "internal");
        // already seeded -> no duplicate work
        assert_eq!(store.seed_from_claude_settings(&settings).unwrap(), 0);
        std::fs::remove_dir_all(&t).unwrap();
    }
}
