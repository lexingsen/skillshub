use crate::config::Paths;
use crate::model::{ProjectDoc, SkillRecord};
use crate::topology::{link_class, LinkClass, Topology};
use serde::Serialize;
use std::collections::BTreeSet;

/// Sources that are themselves consumers; anything else is a tool-owned source.
pub const CONSUMER_SOURCE_IDS: [&str; 2] = ["claude-personal", "agents"];

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CheckItem {
    pub key: String,
    pub detail: String,
    pub suggestion: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CheckResult {
    pub check_id: String,
    pub title: String,
    pub severity: String,
    pub items: Vec<CheckItem>,
    pub summary: String,
}

fn wrap(
    id: &str,
    title: &str,
    severity: &str,
    items: Vec<CheckItem>,
    summary: String,
) -> CheckResult {
    CheckResult {
        check_id: id.into(),
        title: title.into(),
        severity: severity.into(),
        items,
        summary,
    }
}

pub fn check_broken_links(t: &Topology) -> CheckResult {
    let items: Vec<CheckItem> = t
        .skills
        .iter()
        .filter(|s| s.broken)
        .map(|s| {
            item(
                s.name.clone(),
                format!(
                    "name={} source={} target={}",
                    s.name,
                    s.source_id,
                    s.link_target
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default()
                ),
                "Delete or reinstall this symlink",
            )
        })
        .collect();
    let n = items.len();
    let sev = if items.is_empty() { "ok" } else { "error" };
    wrap(
        "broken_links",
        "Broken links",
        sev,
        items,
        format!("broken={}", n),
    )
}

pub fn check_duplicates(t: &Topology) -> CheckResult {
    let mut items = Vec::new();
    let mut groups = 0usize;
    let mut drifted = 0usize;

    for (name, group) in t.by_name() {
        if group.len() < 2 {
            continue;
        }
        let mut has_non_linked = false;
        let mut has_drift = false;
        for i in 0..group.len() {
            for j in (i + 1)..group.len() {
                match link_class(group[i], group[j]) {
                    LinkClass::Linked => {}
                    LinkClass::Duplicate => has_non_linked = true,
                    LinkClass::Distinct => {
                        has_non_linked = true;
                        has_drift = true;
                    }
                }
            }
        }
        if !has_non_linked {
            continue;
        }
        groups += 1;
        if has_drift {
            drifted += 1;
        }
        let mut sources: Vec<&str> = group.iter().map(|r| r.source_id.as_str()).collect();
        sources.sort_unstable();
        sources.dedup();
        items.push(item(
            name.to_string(),
            format!(
                "name={} sources={} content_drift={}",
                name,
                sources.join(","),
                has_drift
            ),
            "Pick one as the source of truth and symlink the other",
        ));
    }

    let sev = if drifted > 0 { "warn" } else { "ok" };
    wrap(
        "duplicates",
        "Duplicates",
        sev,
        items,
        format!("duplicates={} drifted={}", groups, drifted),
    )
}

fn line_diff(a: &str, b: &str) -> usize {
    let mut counts: std::collections::HashMap<&str, i64> = std::collections::HashMap::new();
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
    for (_, v) in counts {
        if v > 0 {
            diff += v as usize;
        }
    }
    diff
}

pub fn check_doc_drift(docs: &[ProjectDoc]) -> CheckResult {
    let mut items = Vec::new();
    for doc in docs {
        let files: Vec<(&str, &std::path::PathBuf)> = [
            ("AGENTS.md", &doc.agents_md),
            ("CLAUDE.md", &doc.claude_md),
            (".cursorrules", &doc.cursorrules),
            (".windsurfrules", &doc.windsurfrules),
        ]
        .into_iter()
        .filter_map(|(name, path)| path.as_ref().map(|p| (name, p)))
        .collect();
        if files.len() < 2 {
            continue;
        }
        let texts: Vec<(&str, String)> = files
            .iter()
            .map(|(name, path)| {
                (
                    *name,
                    std::fs::read(path)
                        .map(|b| String::from_utf8_lossy(&b).to_string())
                        .unwrap_or_default(),
                )
            })
            .collect();
        let base = &texts[0].1;
        if texts.iter().all(|(_, t)| t == base) {
            continue;
        }
        let diff: usize = texts.iter().skip(1).map(|(_, t)| line_diff(base, t)).sum();
        let names: Vec<&str> = texts.iter().map(|(n, _)| *n).collect();
        items.push(item(
            doc.repo.display().to_string(),
            format!(
                "repo={} files={} diff_lines={}",
                doc.repo.display(),
                names.join(","),
                diff
            ),
            "Pick one canonical file and sync it, or mark the difference as intentional",
        ));
    }
    let n = items.len();
    let sev = if n > 0 { "warn" } else { "ok" };
    wrap(
        "doc_drift",
        "Doc drift",
        sev,
        items,
        format!("diverged={}", n),
    )
}

pub fn check_lock_mismatch(paths: &Paths, t: &Topology) -> CheckResult {
    let mut tracked: BTreeSet<String> = BTreeSet::new();
    for f in &paths.lock_files {
        if let Ok(text) = std::fs::read_to_string(f) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(skills) = v.get("skills").and_then(|x| x.as_object()) {
                    for k in skills.keys() {
                        tracked.insert(k.clone());
                    }
                }
            }
        }
    }
    let disk: BTreeSet<String> = t.skills.iter().map(|s| s.name.clone()).collect();
    let untracked: Vec<String> = disk.difference(&tracked).cloned().collect();
    let stale: Vec<String> = tracked.difference(&disk).cloned().collect();

    let mut items = Vec::new();
    for name in &untracked {
        items.push(item(
            name.clone(),
            format!("name={} not_in_lock=true", name),
            "Add it to the lock file or confirm it is a temporary install",
        ));
    }
    for name in &stale {
        items.push(item(
            name.clone(),
            format!("name={} on_disk=false", name),
            "Remove this entry from the lock file",
        ));
    }
    let sev = if items.is_empty() { "ok" } else { "warn" };
    wrap(
        "lock_mismatch",
        "Lock mismatch",
        sev,
        items,
        format!(
            "tracked={} untracked={} stale={}",
            tracked.len(),
            untracked.len(),
            stale.len()
        ),
    )
}

pub fn check_listing_budget(
    t: &Topology,
    context_window_tokens: usize,
    budget_fraction: f64,
) -> CheckResult {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut visible: Vec<&SkillRecord> = Vec::new();
    for s in &t.skills {
        let visible_to_claude =
            s.source_id == "claude-personal" || s.source_id.starts_with("plugin:");
        if visible_to_claude && seen.insert(s.name.as_str()) {
            visible.push(s);
        }
    }
    let chars: usize = visible.iter().map(|s| s.desc_chars).sum();
    let budget_chars = (context_window_tokens as f64 * budget_fraction * 4.0) as usize;

    let mut by_mtime: Vec<&&SkillRecord> = visible.iter().collect();
    by_mtime.sort_by(|a, b| {
        a.mtime
            .partial_cmp(&b.mtime)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut remaining = chars;
    let mut dropped = 0usize;
    for s in by_mtime {
        if remaining <= budget_chars {
            break;
        }
        if s.desc_chars == 0 {
            continue;
        }
        remaining = remaining.saturating_sub(s.desc_chars);
        dropped += 1;
    }

    let items: Vec<CheckItem> = if dropped > 0 {
        vec![item(
            "budget",
            format!(
                "chars={} budget_chars={} dropped_estimate={}",
                chars, budget_chars, dropped
            ),
            "Set long-tail skills to name-only / user-invocable-only, or narrow the hot layer",
        )]
    } else {
        Vec::new()
    };
    let sev = if dropped > 0 { "warn" } else { "ok" };
    wrap(
        "listing_budget",
        "Listing budget",
        sev,
        items,
        format!(
            "visible={} chars={} budget_chars={} dropped_estimate={}",
            visible.len(),
            chars,
            budget_chars,
            dropped
        ),
    )
}

pub fn check_orphans(t: &Topology) -> CheckResult {
    let vis = t.visible_from();
    let mut items = Vec::new();
    for s in &t.skills {
        if CONSUMER_SOURCE_IDS.contains(&s.source_id.as_str()) || s.source_id.starts_with("plugin:")
        {
            continue;
        }
        let count = vis.get(s.name.as_str()).map(|v| v.len()).unwrap_or(0);
        if count == 1 {
            items.push(item(
                s.name.clone(),
                format!("name={} source={} visible_to=0", s.name, s.source_id),
                "Symlink it into claude-personal, or confirm it is only for that tool",
            ));
        }
    }
    let n = items.len();
    let sev = if n > 0 { "warn" } else { "ok" };
    wrap(
        "orphans",
        "Orphan skills",
        sev,
        items,
        format!("orphans={}", n),
    )
}

pub fn check_compiled_stale(paths: &Paths) -> CheckResult {
    let stale = crate::compile::stale_compiled(&paths.home);
    let items: Vec<CheckItem> = stale
        .into_iter()
        .map(|(dest, reason)| {
            item(
                dest.display().to_string(),
                format!("dest={} reason={}", dest.display(), reason),
                "Re-run skillhub compile skills for this source, or delete the copy",
            )
        })
        .collect();
    let n = items.len();
    let sev = if n > 0 { "warn" } else { "ok" };
    wrap(
        "compiled_stale",
        "Compiled artifacts",
        sev,
        items,
        format!("stale={}", n),
    )
}

pub fn run_checks(paths: &Paths, t: &Topology, docs: &[ProjectDoc]) -> Vec<CheckResult> {
    let live_docs: Vec<ProjectDoc> = docs
        .iter()
        .filter(|d| crate::reconcile::diverged_reason(&paths.home, &d.repo).is_none())
        .cloned()
        .collect();
    vec![
        check_broken_links(t),
        check_duplicates(t),
        check_doc_drift(&live_docs),
        check_lock_mismatch(paths, t),
        check_listing_budget(
            t,
            paths.listing_budget_tokens,
            paths.listing_budget_fraction,
        ),
        check_orphans(t),
        check_compiled_stale(paths),
    ]
}

fn item(
    key: impl Into<String>,
    detail: impl Into<String>,
    suggestion: impl Into<String>,
) -> CheckItem {
    CheckItem {
        key: key.into(),
        detail: detail.into(),
        suggestion: suggestion.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn rec(name: &str, source: &str, path: &str) -> SkillRecord {
        SkillRecord {
            name: name.into(),
            source_id: source.into(),
            path: PathBuf::from(path),
            entry_path: PathBuf::from(path),
            is_symlink: false,
            link_target: None,
            broken: false,
            description: "d".into(),
            desc_chars: 1,
            content_hash: "h".into(),
            keywords: Vec::new(),
            mtime: 0.0,
            version: None,
        }
    }

    fn rec_full(
        name: &str,
        source: &str,
        path: &str,
        symlink: bool,
        target: Option<&str>,
        h: &str,
    ) -> SkillRecord {
        SkillRecord {
            is_symlink: symlink,
            link_target: target.map(PathBuf::from),
            content_hash: h.into(),
            keywords: Vec::new(),
            ..rec(name, source, path)
        }
    }

    fn empty_paths() -> Paths {
        Paths {
            home: PathBuf::from("/h"),
            sources: vec![],
            consumers: vec![],
            project_roots: vec![],
            lock_files: vec![],
            listing_budget_tokens: 200_000,
            listing_budget_fraction: 0.01,
        }
    }

    #[test]
    fn broken_symlink_becomes_an_item() {
        let bad = SkillRecord {
            broken: true,
            ..rec("ego-browser", "claude-personal", "/x/ego-browser")
        };
        let t = crate::topology::build(vec![bad], vec![]);
        let r = check_broken_links(&t);
        assert_eq!(r.severity, "error");
        assert_eq!(r.items.len(), 1);
        assert!(r.items[0].detail.contains("ego-browser"));
    }

    #[test]
    fn no_broken_links_is_ok() {
        let t = crate::topology::build(vec![rec("a", "x", "/a")], vec![]);
        assert_eq!(check_broken_links(&t).severity, "ok");
    }

    #[test]
    fn two_copies_same_hash_is_duplicate() {
        let t = crate::topology::build(
            vec![
                rec_full("a", "claude-personal", "/x/a", false, None, "h"),
                rec_full("a", "agents", "/y/a", false, None, "h"),
            ],
            vec![],
        );
        let r = check_duplicates(&t);
        assert_eq!(r.items.len(), 1);
        assert!(r.items[0].detail.contains("content_drift=false"));
    }

    #[test]
    fn drifted_copies_flagged() {
        let t = crate::topology::build(
            vec![
                rec_full("a", "claude-personal", "/x/a", false, None, "1"),
                rec_full("a", "agents", "/y/a", false, None, "2"),
            ],
            vec![],
        );
        assert!(check_duplicates(&t).items[0]
            .detail
            .contains("content_drift=true"));
    }

    #[test]
    fn three_copies_report_one_group_not_three_pairs() {
        let t = crate::topology::build(
            vec![
                rec_full("a", "agents", "/y/a", false, None, "1"),
                rec_full("a", "claude-personal", "/x/a", false, None, "2"),
                rec_full("a", "dcc", "/z/a", false, None, "3"),
            ],
            vec![],
        );
        let r = check_duplicates(&t);
        assert_eq!(r.items.len(), 1, "got {:?}", r.items);
        assert!(r.items[0].detail.contains("agents,claude-personal,dcc"));
    }

    #[test]
    fn plugin_skills_count_toward_listing_budget() {
        let plugin = SkillRecord {
            desc_chars: 100,
            ..rec("p", "plugin:mp/pl@1", "/p")
        };
        let t = crate::topology::build(vec![rec("c", "claude-personal", "/c"), plugin], vec![]);
        assert!(check_listing_budget(&t, 200_000, 0.01)
            .summary
            .contains("visible=2"));
    }

    #[test]
    fn zero_char_skills_do_not_count_as_dropped() {
        let big = SkillRecord {
            desc_chars: 10_000,
            mtime: 1.0,
            ..rec("a", "claude-personal", "/a")
        };
        let empty = SkillRecord {
            desc_chars: 0,
            mtime: 0.0,
            ..rec("b", "claude-personal", "/b")
        };
        let t = crate::topology::build(vec![big, empty], vec![]);
        let r = check_listing_budget(&t, 200_000, 0.01);
        assert!(
            r.summary.contains("dropped_estimate=1"),
            "got {}",
            r.summary
        );
    }

    #[test]
    fn linked_pair_is_not_a_duplicate() {
        let t = crate::topology::build(
            vec![
                rec_full("a", "claude-personal", "/x/a", true, Some("/y/a"), "h"),
                rec_full("a", "agents", "/y/a", false, None, "h"),
            ],
            vec![],
        );
        assert!(check_duplicates(&t).items.is_empty());
    }

    #[test]
    fn identical_docs_are_not_reported() {
        let dir = std::env::temp_dir().join(format!("hubdoc_same_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("AGENTS.md"), "same").unwrap();
        std::fs::write(dir.join("CLAUDE.md"), "same").unwrap();
        let docs = crate::scan::scan_project_docs(std::slice::from_ref(&dir), 3);
        assert!(check_doc_drift(&docs).items.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn diverged_docs_reported_with_line_count() {
        let dir = std::env::temp_dir().join(format!("hubdoc_diff_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("AGENTS.md"), "a\nb\n").unwrap();
        std::fs::write(dir.join("CLAUDE.md"), "a\nc\nd\n").unwrap();
        let docs = crate::scan::scan_project_docs(std::slice::from_ref(&dir), 3);
        let r = check_doc_drift(&docs);
        assert_eq!(r.items.len(), 1);
        assert!(
            r.items[0].detail.contains("diff_lines=3"),
            "got {:?}",
            r.items[0].detail
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn repo_with_only_one_doc_is_ignored() {
        let dir = std::env::temp_dir().join(format!("hubdoc_one_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("CLAUDE.md"), "x").unwrap();
        let docs = crate::scan::scan_project_docs(std::slice::from_ref(&dir), 3);
        assert!(check_doc_drift(&docs).items.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn skills_on_disk_missing_from_lock_are_reported() {
        let dir = std::env::temp_dir().join(format!("hublock_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let lock = dir.join("lock.json");
        std::fs::write(&lock, r#"{"version":3,"skills":{"known":{}}}"#).unwrap();
        let paths = Paths {
            home: dir.clone(),
            sources: vec![],
            consumers: vec![],
            project_roots: vec![],
            lock_files: vec![lock],
            listing_budget_tokens: 200_000,
            listing_budget_fraction: 0.01,
        };
        let t = crate::topology::build(
            vec![
                rec("known", "agents", "/y/k"),
                rec("unknown", "agents", "/y/u"),
            ],
            vec![],
        );
        assert!(check_lock_mismatch(&paths, &t)
            .summary
            .contains("untracked=1"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn over_budget_is_warn_with_dropped_estimate() {
        let big = SkillRecord {
            desc_chars: 10_000,
            ..rec("a", "claude-personal", "/a")
        };
        let t = crate::topology::build(vec![big], vec![]);
        let r = check_listing_budget(&t, 200_000, 0.01);
        assert_eq!(r.severity, "warn");
        assert!(r.summary.contains("dropped_estimate="));
    }

    #[test]
    fn under_budget_is_ok() {
        let t = crate::topology::build(vec![rec("a", "claude-personal", "/a")], vec![]);
        assert_eq!(check_listing_budget(&t, 200_000, 0.01).severity, "ok");
    }

    #[test]
    fn only_claude_visible_skills_count() {
        let t = crate::topology::build(
            vec![rec("a", "agents", "/a"), rec("b", "claude-personal", "/b")],
            vec![],
        );
        assert!(check_listing_budget(&t, 200_000, 0.01)
            .summary
            .contains("visible=1"));
    }

    #[test]
    fn tool_skill_with_no_symlink_is_orphan() {
        let t = crate::topology::build(vec![rec("lonely", "other-tool", "/b/lonely")], vec![]);
        let r = check_orphans(&t);
        assert_eq!(r.items.len(), 1);
        assert!(r.items[0].detail.contains("other-tool"));
    }

    #[test]
    fn linked_tool_skill_is_not_orphan() {
        let t = crate::topology::build(
            vec![
                rec_full("used", "other-tool", "/b/used", false, None, "h"),
                rec_full(
                    "used",
                    "claude-personal",
                    "/c/used",
                    true,
                    Some("/b/used"),
                    "h",
                ),
            ],
            vec![],
        );
        assert!(check_orphans(&t).items.is_empty());
    }

    #[test]
    fn returns_seven_results_in_fixed_order() {
        let t = crate::topology::build(vec![], vec![]);
        let ids: Vec<String> = run_checks(&empty_paths(), &t, &[])
            .into_iter()
            .map(|r| r.check_id)
            .collect();
        assert_eq!(
            ids,
            vec![
                "broken_links",
                "duplicates",
                "doc_drift",
                "lock_mismatch",
                "listing_budget",
                "orphans",
                "compiled_stale"
            ]
        );
    }
}
