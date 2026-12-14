use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceKind {
    Dir,
    PluginCache,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Layer {
    Personal,
    Tool,
    Plugin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceSpec {
    pub id: String,
    pub root: PathBuf,
    pub kind: SourceKind,
    pub layer: Layer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsumerSpec {
    pub id: String,
    pub root: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Paths {
    pub home: PathBuf,
    pub sources: Vec<SourceSpec>,
    pub consumers: Vec<ConsumerSpec>,
    pub project_roots: Vec<PathBuf>,
    pub lock_files: Vec<PathBuf>,
    /// Context window used by the listing-budget check.
    pub listing_budget_tokens: usize,
    /// Fraction of the context window reserved for skill descriptions.
    pub listing_budget_fraction: f64,
}

pub const DEFAULT_SOURCE_IDS: [&str; 2] = ["claude-personal", "agents"];

/// Expand a possibly-globbed root into existing directories.
pub fn expand_roots(pattern: &Path) -> Vec<PathBuf> {
    let text = pattern.to_string_lossy().to_string();
    if text.contains('*') || text.contains('?') || text.contains('[') {
        let mut found: Vec<PathBuf> = glob::glob(&text)
            .map(|paths| {
                paths
                    .filter_map(Result::ok)
                    .filter(|p| p.is_dir())
                    .collect()
            })
            .unwrap_or_default();
        found.sort();
        found
    } else if pattern.is_dir() {
        vec![pattern.to_path_buf()]
    } else {
        Vec::new()
    }
}

impl Paths {
    /// Add directories from `~/.skill-hub/config.toml` on top of the standard layout.
    pub fn apply_config(mut self, cfg: &crate::settings::Config) -> Self {
        use crate::settings::expand_tilde;
        for (i, raw) in cfg.sources.iter().enumerate() {
            self.sources.push(SourceSpec {
                id: format!("extra-{}", i + 1),
                root: expand_tilde(raw, &self.home),
                kind: SourceKind::Dir,
                layer: Layer::Tool,
            });
        }
        if !cfg.projects.is_empty() {
            self.project_roots = cfg
                .projects
                .iter()
                .map(|p| expand_tilde(p, &self.home))
                .collect();
        }
        if let Some(tokens) = cfg.listing_budget_tokens {
            self.listing_budget_tokens = tokens;
        }
        if let Some(fraction) = cfg.listing_budget_fraction {
            self.listing_budget_fraction = fraction;
        }
        self
    }
}

pub fn default_paths(home: &Path) -> Paths {
    let src = |id: &str, rel: &[&str], kind: SourceKind, layer: Layer| {
        let mut root = home.to_path_buf();
        for part in rel {
            root.push(part);
        }
        SourceSpec {
            id: id.to_string(),
            root,
            kind,
            layer,
        }
    };

    let sources = vec![
        src(
            "claude-personal",
            &[".claude", "skills"],
            SourceKind::Dir,
            Layer::Personal,
        ),
        src(
            "agents",
            &[".agents", "skills"],
            SourceKind::Dir,
            Layer::Personal,
        ),
    ];

    let consumers = vec![
        ConsumerSpec {
            id: "claude-personal".into(),
            root: home.join(".claude/skills"),
        },
        ConsumerSpec {
            id: "agents".into(),
            root: home.join(".agents/skills"),
        },
    ];

    Paths {
        home: home.to_path_buf(),
        sources,
        consumers,
        // Scanning project repos is opt-in: `--projects <dir>` / config.
        project_roots: Vec::new(),
        lock_files: vec![
            home.join(".claude/d-skills.lock.json"),
            home.join(".agents/.skill-lock.json"),
        ],
        listing_budget_tokens: 200_000,
        listing_budget_fraction: 0.01,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_standard_sources_by_default() {
        let p = default_paths(Path::new("/fake/home"));
        let ids: Vec<&str> = p.sources.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, DEFAULT_SOURCE_IDS.to_vec());
        assert_eq!(ids, vec!["claude-personal", "agents"]);
    }

    #[test]
    fn claude_personal_root() {
        let p = default_paths(Path::new("/fake/home"));
        assert_eq!(
            p.sources[0].root,
            PathBuf::from("/fake/home/.claude/skills")
        );
    }

    #[test]
    fn agents_is_both_source_and_consumer() {
        let p = default_paths(Path::new("/fake/home"));
        assert!(p.sources.iter().any(|s| s.id == "agents"));
        assert!(p.consumers.iter().any(|c| c.id == "agents"));
    }

    #[test]
    fn apply_config_adds_extra_sources_and_projects() {
        let cfg = crate::settings::Config::parse(
            r#"
sources = ["~/work/skills", "/opt/skills"]
projects = ["~/code"]
"#,
        )
        .unwrap();
        let p = default_paths(Path::new("/home/u")).apply_config(&cfg);
        assert_eq!(p.sources.len(), 4);
        assert_eq!(p.sources[2].root, PathBuf::from("/home/u/work/skills"));
        assert_eq!(p.sources[2].id, "extra-1");
        assert_eq!(p.sources[3].root, PathBuf::from("/opt/skills"));
        assert_eq!(p.project_roots, vec![PathBuf::from("/home/u/code")]);
    }

    #[test]
    fn apply_config_without_projects_keeps_defaults() {
        let p =
            default_paths(Path::new("/home/u")).apply_config(&crate::settings::Config::default());
        assert_eq!(p.sources.len(), 2);
        assert!(p.project_roots.is_empty());
    }

    #[test]
    fn project_roots_are_opt_in() {
        let p = default_paths(Path::new("/fake/home"));
        assert!(p.project_roots.is_empty());
    }

    #[test]
    fn lock_files_include_both_known_locks() {
        let p = default_paths(Path::new("/fake/home"));
        let names: Vec<String> = p
            .lock_files
            .iter()
            .map(|f| f.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert!(names.contains(&"d-skills.lock.json".to_string()));
        assert!(names.contains(&".skill-lock.json".to_string()));
    }

    #[test]
    fn glob_expands_existing_dirs() {
        let base = std::env::temp_dir().join(format!("hubcfg{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("v/1/lib")).unwrap();
        std::fs::create_dir_all(base.join("v/2/lib")).unwrap();
        let mut pattern = base.clone();
        pattern.push("v/*/lib");
        let got = expand_roots(&pattern);
        assert_eq!(got.len(), 2);
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn no_match_returns_empty() {
        assert!(expand_roots(Path::new("/nope/*/nothing")).is_empty());
    }
}
