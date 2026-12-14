use crate::checks::{run_checks, CheckResult};
use crate::config::Paths;
use crate::model::ProjectDoc;
use crate::scan::{scan_plugin_cache, scan_project_docs, scan_skill_dir, scan_skill_dir_cached};
use crate::store::{CacheStats, ScanCache};
use crate::topology::{build, Topology};

/// Same as `collect`, but reuses unchanged skills from the SQLite cache.
pub fn collect_cached(
    paths: &Paths,
    db: &std::path::Path,
) -> (Topology, Vec<CheckResult>, Vec<ProjectDoc>, CacheStats) {
    let cache = match ScanCache::open(db) {
        Ok(c) => c,
        Err(_) => {
            let (t, c, d) = collect(paths);
            return (t, c, d, CacheStats::default());
        }
    };
    let mut skills = Vec::new();
    let mut errs = Vec::new();
    let mut stats = CacheStats::default();

    for source in &paths.sources {
        let (mut found, mut errors, s) = scan_skill_dir_cached(source, &cache);
        skills.append(&mut found);
        errs.append(&mut errors);
        stats.hits += s.hits;
        stats.misses += s.misses;
    }

    let (mut plugin_skills, mut plugin_errors) = scan_plugin_cache(
        &paths.home.join(".claude/plugins/cache"),
        &paths.home.join(".claude/plugins/installed_plugins.json"),
    );
    skills.append(&mut plugin_skills);
    errs.append(&mut plugin_errors);

    if skills.is_empty() {
        errs.push(format!(
            "no skills found under {} — is --home correct?",
            paths.home.display()
        ));
    }

    let topology = build(skills, errs);
    let docs = scan_project_docs(&paths.project_roots, 3);
    let checks = run_checks(paths, &topology, &docs);
    (topology, checks, docs, stats)
}

/// Run every scan and every check. Read-only.
pub fn collect(paths: &Paths) -> (Topology, Vec<CheckResult>, Vec<ProjectDoc>) {
    let mut skills = Vec::new();
    let mut errs = Vec::new();

    for source in &paths.sources {
        let (mut found, mut errors) = scan_skill_dir(source);
        skills.append(&mut found);
        errs.append(&mut errors);
    }

    let (mut plugin_skills, mut plugin_errors) = scan_plugin_cache(
        &paths.home.join(".claude/plugins/cache"),
        &paths.home.join(".claude/plugins/installed_plugins.json"),
    );
    skills.append(&mut plugin_skills);
    errs.append(&mut plugin_errors);

    if skills.is_empty() {
        errs.push(format!(
            "no skills found under {} — is --home correct?",
            paths.home.display()
        ));
    }

    let topology = build(skills, errs);
    let docs = scan_project_docs(&paths.project_roots, 3);
    let checks = run_checks(paths, &topology, &docs);
    (topology, checks, docs)
}

/// Locate one skill record in a report payload by (source_id, name).
pub fn select_skill<'a>(
    payload: &'a serde_json::Value,
    source: &str,
    name: &str,
) -> Option<&'a serde_json::Value> {
    payload.get("skills")?.as_array()?.iter().find(|s| {
        s.get("source_id").and_then(|v| v.as_str()) == Some(source)
            && s.get("name").and_then(|v| v.as_str()) == Some(name)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::default_paths;
    use std::fs;

    #[test]
    fn collect_cached_reports_hits_on_second_run() {
        let home = std::env::temp_dir().join(format!("hubcached_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let skill = home.join(".claude/skills/alpha");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(
            skill.join("SKILL.md"),
            "---\nname: alpha\ndescription: demo\n---\n",
        )
        .unwrap();
        let paths = default_paths(&home);
        let db = home.join(".skill-hub/cache.sqlite");

        let (_, _, _, first) = collect_cached(&paths, &db);
        assert_eq!(first.misses, 1);
        let (_, _, _, second) = collect_cached(&paths, &db);
        assert_eq!(second.hits, 1);
        assert_eq!(second.misses, 0);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn empty_home_is_reported_not_silently_healthy() {
        let home = std::env::temp_dir().join(format!("hubempty_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let paths = default_paths(&home);
        let (topology, checks, _) = collect(&paths);
        assert!(topology.skills.is_empty());
        assert!(topology
            .scan_errors
            .iter()
            .any(|e| e.contains("no skills found")));
        assert_eq!(checks.len(), 7);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn select_skill_matches_on_source_and_name() {
        let payload = serde_json::json!({
            "skills": [
                { "name": "a", "source_id": "agents" },
                { "name": "a", "source_id": "claude-personal" }
            ]
        });
        let hit = select_skill(&payload, "claude-personal", "a").unwrap();
        assert_eq!(hit["source_id"], "claude-personal");
        assert!(select_skill(&payload, "agents", "missing").is_none());
    }

    #[test]
    fn collect_finds_a_skill_and_returns_seven_checks() {
        let home = std::env::temp_dir().join(format!("hubcollect_{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let skill = home.join(".claude/skills/alpha");
        fs::create_dir_all(&skill).unwrap();
        fs::write(
            skill.join("SKILL.md"),
            "---\nname: alpha\ndescription: demo\n---\n",
        )
        .unwrap();

        let paths = default_paths(&home);
        let (topology, checks, _docs) = collect(&paths);

        assert!(topology.skills.iter().any(|s| s.name == "alpha"));
        assert_eq!(checks.len(), 7);
        fs::remove_dir_all(&home).unwrap();
    }
}
