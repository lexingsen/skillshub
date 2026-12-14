use crate::registry::{copy_skill_tree, Registry};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct MarketplaceOutcome {
    pub manifest: PathBuf,
    pub plugins: Vec<String>,
    pub skipped: Vec<String>,
}

/// Build a Claude Code marketplace directory from the local registry.
/// The marketplace root must be a real directory: the platform refuses symlinked roots.
pub fn generate(
    home: &Path,
    out: &Path,
    name: &str,
    include_remote: bool,
) -> Result<MarketplaceOutcome, String> {
    if name.trim().is_empty() {
        return Err("marketplace name must not be empty".into());
    }
    if let Ok(meta) = fs::symlink_metadata(out) {
        if meta.file_type().is_symlink() {
            return Err(format!(
                "{} is a symlink; marketplace roots must be real directories",
                out.display()
            ));
        }
    }
    let plugins_dir = out.join("plugins");
    fs::create_dir_all(&plugins_dir).map_err(|e| e.to_string())?;

    let registry = Registry::at(home);
    let mut plugins = Vec::new();
    let mut skipped = Vec::new();
    for meta in registry.list() {
        if meta.origin == "remote" && !include_remote {
            skipped.push(format!("{} (remote)", meta.name));
            continue;
        }
        let source = registry.version_dir(&meta.name, &meta.latest);
        if !source.is_dir() {
            skipped.push(format!("{} (version missing)", meta.name));
            continue;
        }
        let dest = plugins_dir.join(&meta.name);
        if dest.exists() {
            fs::remove_dir_all(&dest).map_err(|e| e.to_string())?;
        }
        copy_skill_tree(&source, &dest)?;
        plugins.push(serde_json::json!({
            "name": meta.name,
            "source": format!("./plugins/{}", meta.name),
            "description": meta.description,
            "version": meta.latest,
        }));
    }

    let manifest = serde_json::json!({
        "name": name,
        "owner": { "name": "skill-hub" },
        "plugins": plugins,
    });
    let path = out.join(".claude-plugin/marketplace.json");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(
        &path,
        serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let names = manifest["plugins"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|p| p.get("name").and_then(|v| v.as_str()))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    Ok(MarketplaceOutcome {
        manifest: path,
        plugins: names,
        skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::Registry;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(tag: &str) -> Self {
            let p = std::env::temp_dir().join(format!("hubmarket{}_{}", tag, std::process::id()));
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

    fn publish(home: &Path, name: &str, body: &str, origin: &str) {
        let src = home.join("src").join(name);
        fs::create_dir_all(&src).unwrap();
        fs::write(
            src.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: {name} desc\n---\n{body}\n"),
        )
        .unwrap();
        let registry = Registry::at(home);
        registry
            .publish_dir(&src, Some(name), "1.0.0", "now")
            .unwrap();
        registry.set_origin(name, origin).unwrap();
    }

    #[test]
    fn generates_a_marketplace_and_skips_remote_packages() {
        let home = Tmp::new("gen");
        publish(home.path(), "local-one", "b", "local");
        publish(home.path(), "from-github", "b", "remote");

        let out = home.path().join("market");
        let result = generate(home.path(), &out, "my-market", false).unwrap();
        assert_eq!(result.plugins, vec!["local-one"]);
        assert_eq!(result.skipped.len(), 1);

        let text = fs::read_to_string(out.join(".claude-plugin/marketplace.json")).unwrap();
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(json["name"], "my-market");
        assert_eq!(json["plugins"][0]["source"], "./plugins/local-one");
        assert!(out.join("plugins/local-one/SKILL.md").is_file());
        assert!(!out.join("plugins/from-github").exists());
    }

    #[test]
    fn include_remote_copies_everything() {
        let home = Tmp::new("remote");
        publish(home.path(), "from-github", "b", "remote");
        let out = home.path().join("market");
        let result = generate(home.path(), &out, "m", true).unwrap();
        assert_eq!(result.plugins, vec!["from-github"]);
        assert!(out.join("plugins/from-github/SKILL.md").is_file());
    }

    #[cfg(unix)]
    #[test]
    fn refuses_a_symlinked_root() {
        let home = Tmp::new("symlink");
        let real = home.path().join("real");
        fs::create_dir_all(&real).unwrap();
        let link = home.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(generate(home.path(), &link, "m", false).is_err());
    }

    #[test]
    fn empty_name_is_refused() {
        let home = Tmp::new("name");
        let out = home.path().join("market");
        assert!(generate(home.path(), &out, "  ", false).is_err());
    }
}
