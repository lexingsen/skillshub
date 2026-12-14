use crate::model::{SkillRecord, DOC_NAMES};
use crate::scan::hash_skill_dir;
use crate::topology::Topology;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UndoAction {
    pub path: PathBuf,
    pub backup: Option<PathBuf>,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UndoEntry {
    pub id: String,
    pub kind: String,
    pub created_at: String,
    pub actions: Vec<UndoAction>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UndoOutcome {
    pub id: String,
    pub paths: Vec<PathBuf>,
}

/// Append-only log of writes, backed by `~/.skill-hub/undo.json`.
pub struct UndoLog {
    home: PathBuf,
}

impl UndoLog {
    pub fn at(home: &Path) -> Self {
        UndoLog {
            home: home.to_path_buf(),
        }
    }

    fn log_path(&self) -> PathBuf {
        self.home.join(".skill-hub/undo.json")
    }

    fn backups_root(&self) -> PathBuf {
        self.home.join(".skill-hub/backups")
    }

    pub fn entries(&self) -> Vec<UndoEntry> {
        fs::read_to_string(self.log_path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    fn save(&self, entries: &[UndoEntry]) -> Result<(), String> {
        let path = self.log_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(entries).map_err(|e| e.to_string())?;
        fs::write(path, text).map_err(|e| e.to_string())
    }

    /// Start an undoable operation: creates a unique id and its backup folder.
    pub fn begin(&self, kind: &str) -> Result<UndoEntry, String> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let mut id = format!("{}-{:03}", now.as_secs(), now.subsec_millis());
        let backups = self.backups_root();
        for n in 1.. {
            if !backups.join(&id).exists() {
                break;
            }
            id = format!("{}-{:03}-{n}", now.as_secs(), now.subsec_millis());
        }
        fs::create_dir_all(backups.join(&id)).map_err(|e| e.to_string())?;
        Ok(UndoEntry {
            id,
            kind: kind.to_string(),
            created_at: now.as_secs().to_string(),
            actions: Vec::new(),
        })
    }

    pub fn commit(&self, entry: UndoEntry) -> Result<(), String> {
        let mut entries = self.entries();
        entries.insert(0, entry);
        self.save(&entries)
    }

    /// Restore every path in an entry, newest action first, and drop it from the log.
    pub fn undo(&self, id: &str) -> Result<Vec<PathBuf>, String> {
        let mut entries = self.entries();
        let Some(pos) = entries.iter().position(|e| e.id == id) else {
            return Err(format!("unknown undo id: {id}"));
        };
        let entry = entries.remove(pos);
        restore_actions(&entry)?;
        self.save(&entries)?;
        Ok(entry.actions.into_iter().map(|a| a.path).collect())
    }
}

fn restore_actions(entry: &UndoEntry) -> Result<(), String> {
    for action in entry.actions.iter().rev() {
        if action.path.exists() || fs::symlink_metadata(&action.path).is_ok() {
            if action.path.is_dir() && !action.path.is_symlink() {
                fs::remove_dir_all(&action.path).map_err(|e| e.to_string())?;
            } else {
                fs::remove_file(&action.path).map_err(|e| e.to_string())?;
            }
        }
        if let Some(backup) = &action.backup {
            if let Some(parent) = action.path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if fs::rename(backup, &action.path).is_err() {
                copy_tree(backup, &action.path)?;
            }
        }
    }
    Ok(())
}

fn copy_tree(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in walkdir::WalkDir::new(src)
        .into_iter()
        .filter_map(Result::ok)
    {
        let rel = entry.path().strip_prefix(src).unwrap_or(entry.path());
        if rel.as_os_str().is_empty() {
            continue;
        }
        let out = dst.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::copy(entry.path(), &out).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn create_dir_symlink(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}
#[cfg(windows)]
fn create_dir_symlink(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_dir(target, link)
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkPlan {
    pub name: String,
    pub truth: SkillRecord,
    pub replace: Vec<SkillRecord>,
    pub already_linked: Vec<SkillRecord>,
}

/// Decide which duplicates can become symlinks to `from_source`.
/// Refuses when any copy has different content: the user has to pick a truth first.
pub fn plan_link(t: &Topology, name: &str, from_source: &str) -> Result<LinkPlan, String> {
    let group: Vec<&SkillRecord> = t.skills.iter().filter(|s| s.name == name).collect();
    if group.is_empty() {
        return Err(format!("no skill named {name}"));
    }
    let truth = group
        .iter()
        .find(|s| s.source_id == from_source)
        .ok_or_else(|| {
            let have: Vec<&str> = group.iter().map(|s| s.source_id.as_str()).collect();
            format!(
                "{name} is not in source {from_source} (have: {})",
                have.join(", ")
            )
        })?;
    if truth.broken {
        return Err(format!("{} in {} is broken", name, from_source));
    }

    let mut replace = Vec::new();
    let mut already_linked = Vec::new();
    let mut drift = Vec::new();
    let mut blocked = Vec::new();
    for other in group.iter().copied() {
        if other.source_id == truth.source_id {
            continue;
        }
        if other.broken {
            blocked.push(format!("{} in {}", other.name, other.source_id));
            continue;
        }
        if other.is_symlink {
            let points_at_truth = other
                .link_target
                .as_ref()
                .and_then(|t| t.canonicalize().ok())
                .zip(truth.path.canonicalize().ok())
                .map(|(a, b)| a == b)
                .unwrap_or(false);
            if points_at_truth {
                already_linked.push(other.clone());
            } else {
                blocked.push(format!(
                    "{} in {} is already a symlink to {}",
                    other.name,
                    other.source_id,
                    other
                        .link_target
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default()
                ));
            }
            continue;
        }
        if other.content_hash != truth.content_hash {
            drift.push(other.source_id.clone());
        } else {
            replace.push(other.clone());
        }
    }

    if !drift.is_empty() {
        return Err(format!(
            "content differs in: {} — decide on one truth first",
            drift.join(", ")
        ));
    }
    if !blocked.is_empty() {
        return Err(blocked.join("; "));
    }
    Ok(LinkPlan {
        name: name.to_string(),
        truth: (*truth).clone(),
        replace,
        already_linked,
    })
}

/// Replace each planned copy with a symlink to the truth, after backing it up.
pub fn apply_link(home: &Path, plan: &LinkPlan) -> Result<UndoOutcome, String> {
    let log = UndoLog::at(home);
    let mut entry = log.begin("link")?;
    let truth_path = plan
        .truth
        .path
        .canonicalize()
        .unwrap_or_else(|_| plan.truth.path.clone());

    for (i, rec) in plan.replace.iter().enumerate() {
        let path = &rec.entry_path;
        let meta = fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
        if meta.file_type().is_symlink() {
            return Err(format!(
                "{} became a symlink; refusing to touch it",
                path.display()
            ));
        }
        let backup_dir = log
            .backups_root()
            .join(&entry.id)
            .join(format!("{i}-{}", rec.name));
        copy_tree(path, &backup_dir)?;
        entry.actions.push(UndoAction {
            path: path.clone(),
            backup: Some(backup_dir),
            kind: "dir".into(),
        });

        fs::remove_dir_all(path).map_err(|e| e.to_string())?;
        if let Err(e) = create_dir_symlink(&truth_path, path) {
            let _ = restore_actions(&entry);
            return Err(format!(
                "cannot create symlink at {}: {e} (on Windows enable Developer Mode)",
                path.display()
            ));
        }
        let resolved = path
            .canonicalize()
            .map(|p| p == truth_path)
            .unwrap_or(false);
        if !resolved || hash_skill_dir(path) != plan.truth.content_hash {
            let _ = restore_actions(&entry);
            return Err(format!("verification failed for {}", path.display()));
        }
    }

    let paths = entry.actions.iter().map(|a| a.path.clone()).collect();
    let id = entry.id.clone();
    log.commit(entry)?;
    Ok(UndoOutcome { id, paths })
}

#[derive(Debug, Clone, PartialEq)]
pub struct DocSyncPlan {
    pub repo: PathBuf,
    pub truth: PathBuf,
    pub targets: Vec<PathBuf>,
    pub added_headings: Vec<String>,
    pub removed_headings: Vec<String>,
    pub changed_lines: usize,
}

/// Plan replacing every other project doc in `repo` with `truth_name`.
pub fn plan_sync_doc(repo: &Path, truth_name: &str) -> Result<DocSyncPlan, String> {
    if !DOC_NAMES.contains(&truth_name) {
        return Err(format!(
            "unknown doc {truth_name}; expected one of {}",
            DOC_NAMES.join(", ")
        ));
    }
    let truth = repo.join(truth_name);
    if !truth.is_file() {
        return Err(format!("{} not found", truth.display()));
    }
    let targets: Vec<PathBuf> = DOC_NAMES
        .iter()
        .filter(|n| **n != truth_name)
        .map(|n| repo.join(n))
        .filter(|p| p.is_file())
        .collect();
    if targets.is_empty() {
        return Err(format!("{} has no other doc to sync", repo.display()));
    }

    let truth_text = fs::read_to_string(&truth).unwrap_or_default();
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut changed = 0usize;
    for target in &targets {
        let text = fs::read_to_string(target).unwrap_or_default();
        if text == truth_text {
            continue;
        }
        changed += line_diff(&truth_text, &text);
        let (a, r) = heading_diff(&truth_text, &text);
        added.extend(a);
        removed.extend(r);
    }
    added.sort();
    added.dedup();
    removed.sort();
    removed.dedup();
    Ok(DocSyncPlan {
        repo: repo.to_path_buf(),
        truth,
        targets,
        added_headings: added,
        removed_headings: removed,
        changed_lines: changed,
    })
}

fn line_diff(a: &str, b: &str) -> usize {
    let mut counts: BTreeMap<&str, i64> = BTreeMap::new();
    for line in a.lines() {
        *counts.entry(line).or_default() += 1;
    }
    let mut diff = 0usize;
    for line in b.lines() {
        let c = counts.entry(line).or_default();
        if *c > 0 {
            *c -= 1;
        } else {
            diff += 1;
        }
    }
    diff + counts.values().filter(|v| **v > 0).sum::<i64>() as usize
}

fn heading_diff(truth: &str, target: &str) -> (Vec<String>, Vec<String>) {
    let heads = |text: &str| -> Vec<String> {
        text.lines()
            .filter(|l| l.trim_start().starts_with('#'))
            .map(|l| l.trim().to_string())
            .collect()
    };
    let t = heads(truth);
    let o = heads(target);
    let added = t
        .iter()
        .filter(|h| !o.contains(h))
        .cloned()
        .collect::<Vec<_>>();
    let removed = o
        .iter()
        .filter(|h| !t.contains(h))
        .cloned()
        .collect::<Vec<_>>();
    (added, removed)
}

/// Copy the truth doc over every target, backing up the previous contents.
pub fn apply_sync_doc(home: &Path, plan: &DocSyncPlan) -> Result<UndoOutcome, String> {
    let log = UndoLog::at(home);
    let mut entry = log.begin("sync-doc")?;
    for (i, target) in plan.targets.iter().enumerate() {
        let name = target
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("doc-{i}"));
        let backup = log
            .backups_root()
            .join(&entry.id)
            .join(format!("{i}-{name}"));
        if let Some(parent) = backup.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::copy(target, &backup).map_err(|e| e.to_string())?;
        entry.actions.push(UndoAction {
            path: target.clone(),
            backup: Some(backup),
            kind: "file".into(),
        });
        fs::copy(&plan.truth, target).map_err(|e| e.to_string())?;
        if fs::read_to_string(target).unwrap_or_default()
            != fs::read_to_string(&plan.truth).unwrap_or_default()
        {
            let _ = restore_actions(&entry);
            return Err(format!("verification failed for {}", target.display()));
        }
    }
    let paths = entry.actions.iter().map(|a| a.path.clone()).collect();
    let id = entry.id.clone();
    log.commit(entry)?;
    Ok(UndoOutcome { id, paths })
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct DivergedFile {
    #[serde(default)]
    repos: BTreeMap<String, String>,
}

fn diverged_path(home: &Path) -> PathBuf {
    home.join(".skill-hub/diverged.json")
}

fn repo_key(repo: &Path) -> String {
    repo.canonicalize()
        .unwrap_or_else(|_| repo.to_path_buf())
        .display()
        .to_string()
}

/// Record that a repo's docs are intentionally different; doctor stops reporting it.
pub fn mark_diverged(home: &Path, repo: &Path, reason: &str) -> Result<(), String> {
    let path = diverged_path(home);
    let mut file: DivergedFile = fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    file.repos.insert(repo_key(repo), reason.to_string());
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(
        path,
        serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

pub fn diverged_reason(home: &Path, repo: &Path) -> Option<String> {
    let file: DivergedFile = fs::read_to_string(diverged_path(home))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())?;
    file.repos.get(&repo_key(repo)).cloned()
}

pub fn unmark_diverged(home: &Path, repo: &Path) -> Result<bool, String> {
    let path = diverged_path(home);
    let mut file: DivergedFile = fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let removed = file.repos.remove(&repo_key(repo)).is_some();
    if removed {
        fs::write(
            path,
            serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SkillRecord;

    struct Tmp(PathBuf);

    impl Tmp {
        fn new(tag: &str) -> Self {
            let p =
                std::env::temp_dir().join(format!("hubreconcile{}_{}", tag, std::process::id()));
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

    fn make_skill(root: &Path, name: &str, body: &str) -> PathBuf {
        let dir = root.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: d\n---\n{body}\n"),
        )
        .unwrap();
        dir
    }

    fn record(source: &str, path: PathBuf, name: &str) -> SkillRecord {
        SkillRecord {
            name: name.into(),
            source_id: source.into(),
            entry_path: path.clone(),
            path,
            is_symlink: false,
            link_target: None,
            broken: false,
            description: "d".into(),
            desc_chars: 1,
            content_hash: String::new(),
            keywords: Vec::new(),
            mtime: 0.0,
            version: None,
        }
    }

    fn topology_for(home: &Path, name: &str) -> Topology {
        let a = make_skill(&home.join("a"), name, "same");
        let b = make_skill(&home.join("b"), name, "same");
        let mut ra = record("a", a.clone(), name);
        ra.content_hash = hash_skill_dir(&a);
        let mut rb = record("b", b.clone(), name);
        rb.content_hash = hash_skill_dir(&b);
        Topology {
            skills: vec![ra, rb],
            edges: vec![],
            scan_errors: vec![],
        }
    }

    #[test]
    fn link_replaces_a_duplicate_and_undo_restores_it() {
        let home = Tmp::new("link");
        let t = topology_for(home.path(), "demo");
        let plan = plan_link(&t, "demo", "a").unwrap();
        assert_eq!(plan.replace.len(), 1);
        assert_eq!(plan.replace[0].source_id, "b");

        let outcome = apply_link(home.path(), &plan).unwrap();
        let link = home.path().join("b/demo");
        assert!(fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert!(link.join("SKILL.md").is_file());

        UndoLog::at(home.path()).undo(&outcome.id).unwrap();
        assert!(!fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert!(link.join("SKILL.md").is_file());
    }

    #[test]
    fn link_refuses_when_content_differs() {
        let home = Tmp::new("drift");
        let a = make_skill(&home.path().join("a"), "demo", "one");
        let b = make_skill(&home.path().join("b"), "demo", "two");
        let mut ra = record("a", a.clone(), "demo");
        ra.content_hash = hash_skill_dir(&a);
        let mut rb = record("b", b.clone(), "demo");
        rb.content_hash = hash_skill_dir(&b);
        let t = Topology {
            skills: vec![ra, rb],
            edges: vec![],
            scan_errors: vec![],
        };
        let err = plan_link(&t, "demo", "a").unwrap_err();
        assert!(err.contains("content differs"), "{err}");
    }

    #[test]
    fn link_needs_the_truth_source() {
        let home = Tmp::new("missing");
        let t = topology_for(home.path(), "demo");
        assert!(plan_link(&t, "demo", "nope").is_err());
        assert!(plan_link(&t, "ghost", "a").is_err());
    }

    #[test]
    fn sync_doc_copies_truth_and_undo_restores() {
        let home = Tmp::new("doc");
        let repo = home.path().join("repo");
        fs::create_dir_all(&repo).unwrap();
        fs::write(repo.join("AGENTS.md"), "# A\none\n").unwrap();
        fs::write(repo.join("CLAUDE.md"), "# B\ntwo\n").unwrap();

        let plan = plan_sync_doc(&repo, "AGENTS.md").unwrap();
        assert_eq!(plan.targets.len(), 1);
        assert!(plan.changed_lines > 0);

        let outcome = apply_sync_doc(home.path(), &plan).unwrap();
        assert_eq!(
            fs::read_to_string(repo.join("CLAUDE.md")).unwrap(),
            fs::read_to_string(repo.join("AGENTS.md")).unwrap()
        );

        UndoLog::at(home.path()).undo(&outcome.id).unwrap();
        assert_eq!(
            fs::read_to_string(repo.join("CLAUDE.md")).unwrap(),
            "# B\ntwo\n"
        );
    }

    #[test]
    fn mark_diverged_is_readable_and_removable() {
        let home = Tmp::new("diverged");
        let repo = home.path().join("repo");
        fs::create_dir_all(&repo).unwrap();
        assert!(diverged_reason(home.path(), &repo).is_none());
        mark_diverged(home.path(), &repo, "intentional").unwrap();
        assert_eq!(
            diverged_reason(home.path(), &repo).as_deref(),
            Some("intentional")
        );
        assert!(unmark_diverged(home.path(), &repo).unwrap());
        assert!(diverged_reason(home.path(), &repo).is_none());
    }

    #[test]
    fn undo_unknown_id_is_an_error() {
        let home = Tmp::new("undo");
        assert!(UndoLog::at(home.path()).undo("nope").is_err());
    }
}
