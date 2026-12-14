use crate::scan::read_description;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const SKIP_DIRS: [&str; 5] = [".git", "node_modules", "target", "__pycache__", ".DS_Store"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VersionEntry {
    pub version: String,
    pub sha256: String,
    pub published_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PackageMeta {
    pub name: String,
    pub description: String,
    pub latest: String,
    pub versions: Vec<VersionEntry>,
    /// "local" for `skillhub publish`, "remote" for packages installed from a marketplace.
    #[serde(default)]
    pub origin: String,
}

pub struct Registry {
    pub root: PathBuf,
}

impl Registry {
    pub fn at(home: &Path) -> Self {
        Registry {
            root: home.join(".skill-hub/registry"),
        }
    }

    pub fn package_dir(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    pub fn version_dir(&self, name: &str, version: &str) -> PathBuf {
        self.package_dir(name).join(version)
    }

    pub fn list(&self) -> Vec<PackageMeta> {
        let mut out = Vec::new();
        let Ok(entries) = fs::read_dir(&self.root) else {
            return out;
        };
        for entry in entries.filter_map(Result::ok) {
            let meta_path = entry.path().join("meta.json");
            if let Ok(text) = fs::read_to_string(meta_path) {
                if let Ok(meta) = serde_json::from_str::<PackageMeta>(&text) {
                    out.push(meta);
                }
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    pub fn get(&self, name: &str) -> Option<PackageMeta> {
        let text = fs::read_to_string(self.package_dir(name).join("meta.json")).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Mark where a package came from, so a generated marketplace can skip remote forks.
    pub fn set_origin(&self, name: &str, origin: &str) -> Result<(), String> {
        let mut meta = self
            .get(name)
            .ok_or_else(|| format!("unknown package: {name}"))?;
        meta.origin = origin.to_string();
        let text = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
        fs::write(self.package_dir(name).join("meta.json"), text).map_err(|e| e.to_string())
    }

    /// Remove one version. Removing the last version removes the whole package.
    pub fn remove_version(&self, name: &str, version: &str) -> Result<(), String> {
        if !is_valid_name(name)
            || version.contains('/')
            || version.contains('\\')
            || version == ".."
        {
            return Err("invalid package name or version".into());
        }
        let mut meta = self
            .get(name)
            .ok_or_else(|| format!("unknown package: {name}"))?;
        let dir = self.version_dir(name, version);
        if !dir.is_dir() {
            return Err(format!("{name} {version} is not in the registry"));
        }
        fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
        meta.versions.retain(|v| v.version != version);
        if meta.versions.is_empty() {
            fs::remove_dir_all(self.package_dir(name)).map_err(|e| e.to_string())?;
            return Ok(());
        }
        meta.versions.sort_by(|a, b| a.version.cmp(&b.version));
        meta.latest = meta.versions.last().unwrap().version.clone();
        let text = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
        fs::write(self.package_dir(name).join("meta.json"), text).map_err(|e| e.to_string())
    }

    pub fn remove_package(&self, name: &str) -> Result<(), String> {
        if !is_valid_name(name) {
            return Err(format!("invalid package name: {name}"));
        }
        let dir = self.package_dir(name);
        if !dir.is_dir() {
            return Err(format!("unknown package: {name}"));
        }
        fs::remove_dir_all(dir).map_err(|e| e.to_string())
    }

    /// Copy a skill directory into the registry under `<name>/<version>`.
    pub fn publish_dir(
        &self,
        source: &Path,
        name: Option<&str>,
        version: &str,
        now: &str,
    ) -> Result<PackageMeta, String> {
        let skill_md = source.join("SKILL.md");
        if !skill_md.is_file() {
            return Err(format!("{} has no SKILL.md", source.display()));
        }
        let name = match name {
            Some(n) => n.to_string(),
            None => source
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .ok_or_else(|| "cannot derive a name".to_string())?,
        };
        if !is_valid_name(&name) {
            return Err(format!("invalid package name: {name}"));
        }

        let description = read_description(&skill_md);
        let dest = self.version_dir(&name, version);
        if dest.exists() {
            return Err(format!("{} {} already published", name, version));
        }
        copy_skill_tree(source, &dest)?;

        let sha = crate::scan::hash_skill_dir(&dest);
        let mut meta = self.get(&name).unwrap_or(PackageMeta {
            name: name.clone(),
            description: description.clone(),
            latest: version.to_string(),
            versions: Vec::new(),
            origin: "local".to_string(),
        });
        meta.description = description;
        meta.latest = version.to_string();
        meta.versions.push(VersionEntry {
            version: version.to_string(),
            sha256: sha,
            published_at: now.to_string(),
        });
        meta.versions.sort_by(|a, b| a.version.cmp(&b.version));
        let text = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
        fs::write(self.package_dir(&name).join("meta.json"), text).map_err(|e| e.to_string())?;
        Ok(meta)
    }

    /// Install a published version into an agent's skills directory.
    pub fn install(
        &self,
        name: &str,
        version: Option<&str>,
        target_root: &Path,
        force: bool,
    ) -> Result<PathBuf, String> {
        let meta = self
            .get(name)
            .ok_or_else(|| format!("unknown package: {name}"))?;
        let version = version.unwrap_or(&meta.latest).to_string();
        let source = self.version_dir(name, &version);
        if !source.is_dir() {
            return Err(format!("{} {} not in registry", name, version));
        }
        let dest = target_root.join(name);
        if dest.exists() {
            if !force {
                return Err(format!(
                    "{} already exists — pass --force to replace",
                    dest.display()
                ));
            }
            remove_tree(&dest)?;
        }
        copy_skill_tree(&source, &dest)?;
        Ok(dest)
    }

    pub fn remove(&self, name: &str, version: Option<&str>) -> Result<(), String> {
        let path = match version {
            Some(v) => self.version_dir(name, v),
            None => self.package_dir(name),
        };
        if !path.exists() {
            return Err(format!("{} does not exist", path.display()));
        }
        remove_tree(&path)
    }
}

pub fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        && !name.starts_with('.')
}

pub(crate) fn copy_skill_tree(source: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    for entry in walkdir::WalkDir::new(source)
        .follow_links(true)
        .into_iter()
        .filter_map(Result::ok)
    {
        let rel = entry.path().strip_prefix(source).unwrap_or(entry.path());
        if rel.as_os_str().is_empty() {
            continue;
        }
        if rel
            .components()
            .any(|c| SKIP_DIRS.contains(&c.as_os_str().to_string_lossy().as_ref()))
        {
            continue;
        }
        let target = dest.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        } else if entry.path().is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::copy(entry.path(), &target).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn remove_tree(path: &Path) -> Result<(), String> {
    if path.is_dir() {
        fs::remove_dir_all(path).map_err(|e| e.to_string())
    } else {
        fs::remove_file(path).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("hubreg{}_{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn make_skill(root: &Path, name: &str, desc: &str) -> PathBuf {
        let d = root.join(name);
        fs::create_dir_all(&d).unwrap();
        fs::write(
            d.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: {desc}\n---\nbody\n"),
        )
        .unwrap();
        d
    }

    #[test]
    fn publish_copies_tree_and_writes_meta() {
        let t = tmp("publish");
        let src = make_skill(&t, "demo", "demo skill");
        fs::write(src.join("run.sh"), "echo hi").unwrap();
        let reg = Registry::at(&t);
        let meta = reg
            .publish_dir(&src, None, "0.1.0", "2026-12-14T00:00:00Z")
            .unwrap();
        assert_eq!(meta.name, "demo");
        assert_eq!(meta.description, "demo skill");
        assert!(reg.version_dir("demo", "0.1.0").join("run.sh").is_file());
        assert_eq!(reg.list().len(), 1);
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn publishing_same_version_twice_is_refused() {
        let t = tmp("dupver");
        let src = make_skill(&t, "demo", "d");
        let reg = Registry::at(&t);
        reg.publish_dir(&src, None, "1.0.0", "now").unwrap();
        assert!(reg.publish_dir(&src, None, "1.0.0", "now").is_err());
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn second_version_updates_latest_and_keeps_history() {
        let t = tmp("ver2");
        let src = make_skill(&t, "demo", "d");
        let reg = Registry::at(&t);
        reg.publish_dir(&src, None, "1.0.0", "a").unwrap();
        reg.publish_dir(&src, None, "1.1.0", "b").unwrap();
        let meta = reg.get("demo").unwrap();
        assert_eq!(meta.latest, "1.1.0");
        assert_eq!(meta.versions.len(), 2);
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn names_with_path_separators_are_rejected() {
        let t = tmp("badname");
        let src = make_skill(&t, "demo", "d");
        let reg = Registry::at(&t);
        assert!(reg
            .publish_dir(&src, Some("../escape"), "1.0.0", "now")
            .is_err());
        assert!(reg
            .publish_dir(&src, Some("ok-name_1.2"), "1.0.0", "now")
            .is_ok());
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn install_into_target_and_refuse_overwrite() {
        let t = tmp("install");
        let src = make_skill(&t, "demo", "d");
        let reg = Registry::at(&t);
        reg.publish_dir(&src, None, "1.0.0", "now").unwrap();
        let target = t.join("agents/skills");
        let dest = reg.install("demo", None, &target, false).unwrap();
        assert!(dest.join("SKILL.md").is_file());
        assert!(reg.install("demo", None, &target, false).is_err());
        assert!(reg.install("demo", None, &target, true).is_ok());
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn removing_a_version_updates_latest_and_the_last_removes_the_package() {
        let t = tmp("remove");
        let src = make_skill(&t, "demo", "d");
        let reg = Registry::at(&t);
        reg.publish_dir(&src, None, "1.0.0", "a").unwrap();
        reg.publish_dir(&src, None, "1.1.0", "b").unwrap();

        reg.remove_version("demo", "1.1.0").unwrap();
        let meta = reg.get("demo").unwrap();
        assert_eq!(meta.latest, "1.0.0");
        assert_eq!(meta.versions.len(), 1);
        assert!(!reg.version_dir("demo", "1.1.0").exists());

        reg.remove_version("demo", "1.0.0").unwrap();
        assert!(reg.get("demo").is_none());
        assert!(!reg.package_dir("demo").exists());
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn removing_a_package_and_traversal_are_checked() {
        let t = tmp("removepkg");
        let src = make_skill(&t, "demo", "d");
        let reg = Registry::at(&t);
        reg.publish_dir(&src, None, "1.0.0", "a").unwrap();
        assert!(reg.remove_version("demo", "../x").is_err());
        assert!(reg.remove_package("../escape").is_err());
        reg.remove_package("demo").unwrap();
        assert!(reg.list().is_empty());
        assert!(reg.remove_package("demo").is_err());
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn install_unknown_package_fails() {
        let t = tmp("unknown");
        let reg = Registry::at(&t);
        assert!(reg.install("nope", None, &t.join("x"), false).is_err());
        fs::remove_dir_all(&t).unwrap();
    }
}
