use crate::model::{Edge, SkillRecord};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Default)]
pub struct Topology {
    pub skills: Vec<SkillRecord>,
    pub edges: Vec<Edge>,
    pub scan_errors: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LinkClass {
    Linked,
    Duplicate,
    Distinct,
}

fn same_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

fn points_at(a: &SkillRecord, b: &SkillRecord) -> bool {
    a.is_symlink
        && a.link_target
            .as_ref()
            .map(|t| same_path(t, &b.path))
            .unwrap_or(false)
}

pub fn link_class(a: &SkillRecord, b: &SkillRecord) -> LinkClass {
    if points_at(a, b) || points_at(b, a) {
        LinkClass::Linked
    } else if !a.content_hash.is_empty() && a.content_hash == b.content_hash {
        LinkClass::Duplicate
    } else {
        LinkClass::Distinct
    }
}

pub fn build(mut skills: Vec<SkillRecord>, scan_errors: Vec<String>) -> Topology {
    skills.sort_by(|a, b| a.name.cmp(&b.name).then(a.source_id.cmp(&b.source_id)));
    let mut edges = Vec::new();
    for i in 0..skills.len() {
        for j in (i + 1)..skills.len() {
            if skills[i].name != skills[j].name {
                continue;
            }
            let (a, b) = (&skills[i], &skills[j]);
            match link_class(a, b) {
                LinkClass::Linked => {
                    let (src, dst) = if points_at(a, b) {
                        (b.source_id.clone(), a.source_id.clone())
                    } else {
                        (a.source_id.clone(), b.source_id.clone())
                    };
                    edges.push(Edge {
                        kind: "symlink".into(),
                        src,
                        dst,
                        skill: a.name.clone(),
                    });
                }
                cls => edges.push(Edge {
                    kind: if cls == LinkClass::Duplicate {
                        "copy"
                    } else {
                        "namesake"
                    }
                    .into(),
                    src: a.source_id.clone(),
                    dst: b.source_id.clone(),
                    skill: a.name.clone(),
                }),
            }
        }
    }
    Topology {
        skills,
        edges,
        scan_errors,
    }
}

impl Topology {
    pub fn by_name(&self) -> BTreeMap<&str, Vec<&SkillRecord>> {
        let mut map: BTreeMap<&str, Vec<&SkillRecord>> = BTreeMap::new();
        for s in &self.skills {
            map.entry(s.name.as_str()).or_default().push(s);
        }
        map
    }

    pub fn visible_from(&self) -> BTreeMap<&str, Vec<&str>> {
        let mut map: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for s in &self.skills {
            let entry = map.entry(s.name.as_str()).or_default();
            if !entry.contains(&s.source_id.as_str()) {
                entry.push(s.source_id.as_str());
            }
        }
        for v in map.values_mut() {
            v.sort();
        }
        map
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn rec(
        name: &str,
        source: &str,
        path: &str,
        symlink: bool,
        target: Option<&str>,
        h: &str,
    ) -> SkillRecord {
        SkillRecord {
            name: name.into(),
            source_id: source.into(),
            path: PathBuf::from(path),
            entry_path: PathBuf::from(path),
            is_symlink: symlink,
            link_target: target.map(PathBuf::from),
            broken: false,
            description: "d".into(),
            desc_chars: 1,
            content_hash: h.into(),
            keywords: Vec::new(),
            mtime: 0.0,
            version: None,
        }
    }

    #[test]
    fn symlink_produces_symlink_edge() {
        let t = build(
            vec![
                rec("a", "claude-personal", "/x/a", true, Some("/y/a"), "h"),
                rec("a", "agents", "/y/a", false, None, "h"),
            ],
            vec![],
        );
        assert_eq!(t.edges.len(), 1);
        assert_eq!(t.edges[0].kind, "symlink");
        assert_eq!(t.edges[0].src, "agents");
        assert_eq!(t.edges[0].dst, "claude-personal");
    }

    #[test]
    fn copy_produces_copy_edge() {
        let t = build(
            vec![
                rec("a", "claude-personal", "/x/a", false, None, "h"),
                rec("a", "agents", "/y/a", false, None, "h"),
            ],
            vec![],
        );
        assert_eq!(t.edges[0].kind, "copy");
    }

    #[test]
    fn visible_from_lists_all_sources_by_name() {
        let t = build(
            vec![
                rec("a", "claude-personal", "/x/a", false, None, "h"),
                rec("a", "agents", "/y/a", false, None, "h"),
            ],
            vec![],
        );
        let vis = t.visible_from();
        let sources = vis.get("a").unwrap();
        assert_eq!(sources, &vec!["agents", "claude-personal"]);
    }

    #[test]
    fn same_name_different_content_is_a_namesake_not_a_copy() {
        let t = build(
            vec![
                rec("a", "agents", "/y/a", false, None, "1"),
                rec("a", "claude-personal", "/x/a", false, None, "2"),
            ],
            vec![],
        );
        assert_eq!(t.edges[0].kind, "namesake");
    }

    #[test]
    fn scan_errors_are_preserved() {
        let t = build(vec![], vec!["boom".into()]);
        assert_eq!(t.scan_errors, vec!["boom".to_string()]);
    }

    #[test]
    fn symlink_to_the_other_is_linked() {
        let a = rec("a", "claude-personal", "/x/a", true, Some("/y/a"), "h");
        let b = rec("a", "agents", "/y/a", false, None, "h");
        assert_eq!(link_class(&a, &b), LinkClass::Linked);
    }

    #[test]
    fn same_content_no_symlink_is_duplicate() {
        let a = rec("a", "x", "/x/a", false, None, "h");
        let b = rec("a", "y", "/y/a", false, None, "h");
        assert_eq!(link_class(&a, &b), LinkClass::Duplicate);
    }

    #[test]
    fn different_content_is_distinct() {
        let a = rec("a", "x", "/x/a", false, None, "1");
        let b = rec("a", "y", "/y/a", false, None, "2");
        assert_eq!(link_class(&a, &b), LinkClass::Distinct);
    }
}
