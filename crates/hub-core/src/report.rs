use crate::checks::CheckResult;
use crate::model::ProjectDoc;
use crate::topology::Topology;
use serde_json::json;

pub fn to_json(t: &Topology, checks: &[CheckResult], docs: &[ProjectDoc]) -> serde_json::Value {
    json!({
        "skills": t.skills,
        "edges": t.edges,
        "scan_errors": t.scan_errors,
        "checks": checks,
        "project_docs": docs,
    })
}

pub fn to_markdown(t: &Topology, checks: &[CheckResult]) -> String {
    let mut out = String::new();
    out.push_str("# skill-hub health report\n\n");
    out.push_str("| metric | value |\n|---|---|\n");
    out.push_str(&format!("| skills | {} |\n", t.skills.len()));
    out.push_str(&format!("| edges | {} |\n", t.edges.len()));
    out.push_str(&format!("| scan_errors | {} |\n\n", t.scan_errors.len()));

    for check in checks {
        out.push_str(&format!("## {} ({})\n\n", check.title, check.check_id));
        out.push_str(&format!("{}  \n\n", check.summary));
        for item in &check.items {
            out.push_str(&format!("- {}\n", item.detail));
            out.push_str(&format!("  Suggestion: {}\n", item.suggestion));
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_lists_every_check_title() {
        let t = Topology::default();
        let checks = crate::checks::run_checks(
            &crate::config::Paths {
                home: std::path::PathBuf::from("/h"),
                sources: vec![],
                consumers: vec![],
                project_roots: vec![],
                lock_files: vec![],
                listing_budget_tokens: 200_000,
                listing_budget_fraction: 0.01,
            },
            &t,
            &[],
        );
        let md = to_markdown(&t, &checks);
        for title in [
            "Broken links",
            "Duplicates",
            "Doc drift",
            "Lock mismatch",
            "Listing budget",
            "Orphan skills",
            "Compiled artifacts",
        ] {
            assert!(md.contains(title), "missing {title}");
        }
    }

    #[test]
    fn json_has_all_keys() {
        let t = Topology::default();
        let v = to_json(&t, &[], &[]);
        for key in ["skills", "edges", "scan_errors", "checks", "project_docs"] {
            assert!(v.get(key).is_some(), "missing {key}");
        }
    }
}
