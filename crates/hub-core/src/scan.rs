use crate::config::{expand_roots, Layer, SourceSpec};
use crate::model::SkillRecord;
use crate::store::{fingerprint_dir, CacheStats, ScanCache};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub const MAX_SYMLINK_HOPS: usize = 8;

/// Read the `description:` line from a SKILL.md frontmatter block.
pub fn read_description(skill_md: &Path) -> String {
    let bytes = match fs::read(skill_md) {
        Ok(b) => b,
        Err(_) => return String::new(),
    };
    let head = &bytes[..bytes.len().min(8192)];
    let text = String::from_utf8_lossy(head);
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let Some(rest) = line.strip_prefix("description:") else {
            continue;
        };
        let value = rest.trim();
        if !value.is_empty() && value != "|" && value != ">" && value != "|-" && value != ">-" {
            return value.trim_matches('"').trim_matches('\'').to_string();
        }
        let mut parts = Vec::new();
        for follow in lines.iter().skip(i + 1) {
            if follow.trim().is_empty() {
                if parts.is_empty() {
                    continue;
                }
                break;
            }
            if !follow.starts_with([' ', '\t']) {
                break;
            }
            let piece = follow.trim();
            if piece.starts_with('-') || piece.starts_with('#') {
                break;
            }
            parts.push(piece);
        }
        return parts.join(" ");
    }
    String::new()
}

/// Read `triggers:` / `tags:` from the frontmatter as searchable keywords.
pub fn read_keywords(skill_md: &Path) -> Vec<String> {
    let Ok(bytes) = fs::read(skill_md) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(8192)]);
    let mut in_frontmatter = false;
    let mut collecting = false;
    let mut out = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed == "---" {
            if !in_frontmatter {
                in_frontmatter = true;
                continue;
            }
            break;
        }
        if !in_frontmatter {
            continue;
        }
        if collecting {
            if let Some(item) = trimmed.strip_prefix("- ") {
                push_keyword(&mut out, item);
                continue;
            }
            collecting = false;
        }
        let Some((key, value)) = trimmed.split_once(':') else {
            continue;
        };
        if key != "triggers" && key != "tags" {
            continue;
        }
        let value = value.trim();
        if value.is_empty() {
            collecting = true;
            continue;
        }
        for item in value
            .trim_matches(['[', ']'])
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            push_keyword(&mut out, item);
        }
    }
    out.sort();
    out.dedup();
    out
}

fn push_keyword(out: &mut Vec<String>, raw: &str) {
    let value = raw.trim().trim_matches('"').trim_matches('\'');
    if !value.is_empty() && value.len() <= 64 {
        out.push(value.to_string());
    }
}

/// Stable hash over every markdown file in a skill directory.
pub fn hash_skill_dir(dir: &Path) -> String {
    // Bound the work: a skill with a 200 MB asset must not make `hub map` slow.
    // Size is always hashed, so files that differ only past the cap still differ
    // whenever their sizes differ; identical size + identical prefix is treated as equal.
    const MAX_HASH_BYTES: u64 = 1 << 20;
    const SKIP_DIRS: [&str; 4] = ["node_modules", ".git", "target", "__pycache__"];

    let mut files: Vec<(String, u64, Vec<u8>)> = Vec::new();
    for entry in walkdir::WalkDir::new(dir)
        .follow_links(true)
        .into_iter()
        .filter_map(Result::ok)
    {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if name == ".DS_Store" {
            continue;
        }
        let rel = path
            .strip_prefix(dir)
            .unwrap_or(path)
            .to_string_lossy()
            .to_string();
        if rel
            .split('/')
            .any(|component| SKIP_DIRS.contains(&component))
        {
            continue;
        }
        let Ok(meta) = path.metadata() else { continue };
        let mut buf = Vec::new();
        if let Ok(file) = fs::File::open(path) {
            use std::io::Read;
            let _ = file.take(MAX_HASH_BYTES).read_to_end(&mut buf);
        }
        files.push((rel, meta.len(), buf));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut hasher = Sha256::new();
    for (rel, size, bytes) in files {
        hasher.update((rel.len() as u64).to_le_bytes());
        hasher.update(rel.as_bytes());
        hasher.update(size.to_le_bytes());
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(&bytes);
        hasher.update([0u8]);
    }
    format!("{:x}", hasher.finalize())
}

/// Follow a symlink chain, refusing to loop forever.
fn resolve_symlink(path: &Path) -> Result<PathBuf, String> {
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut cur = path.to_path_buf();
    for _ in 0..=MAX_SYMLINK_HOPS {
        match fs::symlink_metadata(&cur) {
            Ok(meta) if meta.file_type().is_symlink() => {
                if seen.iter().any(|p| p == &cur) {
                    return Err(format!("symlink cycle at {}", cur.display()));
                }
                seen.push(cur.clone());
                let target =
                    fs::read_link(&cur).map_err(|e| format!("{}: {}", cur.display(), e))?;
                cur = if target.is_absolute() {
                    target
                } else {
                    cur.parent().unwrap_or(Path::new(".")).join(target)
                };
            }
            // Terminal: a real file, or a dangling target the caller marks broken.
            _ => return Ok(cur),
        }
    }
    Err(format!("too many symlink hops: {}", path.display()))
}

/// Scan one directory-based source. Returns (records, scan_errors).
/// Scan skills installed by plugins, using installed_plugins.json as the source of truth.
pub fn scan_plugin_cache(
    cache_root: &Path,
    installed_json: &Path,
) -> (Vec<SkillRecord>, Vec<String>) {
    let mut recs = Vec::new();
    let mut errs = Vec::new();

    if !cache_root.is_dir() {
        errs.push(format!(
            "plugin cache root missing: {}",
            cache_root.display()
        ));
        return (recs, errs);
    }
    let text = match fs::read_to_string(installed_json) {
        Ok(t) => t,
        Err(e) => {
            errs.push(format!("{}: {}", installed_json.display(), e));
            return (recs, errs);
        }
    };
    let parsed: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            errs.push(format!("{}: {}", installed_json.display(), e));
            return (recs, errs);
        }
    };
    let empty = serde_json::Map::new();
    let plugins = parsed
        .get("plugins")
        .and_then(|v| v.as_object())
        .unwrap_or(&empty);

    for (key, entries) in plugins {
        let (name, marketplace) = match key.split_once('@') {
            Some((n, m)) => (n.to_string(), m.to_string()),
            None => (key.clone(), "unknown".to_string()),
        };
        let first = entries.as_array().and_then(|a| a.first());
        let install = first
            .and_then(|e| e.get("installPath"))
            .and_then(|v| v.as_str());
        let version = first
            .and_then(|e| e.get("version"))
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();
        let install = match install {
            Some(p) => PathBuf::from(p),
            None => {
                errs.push(format!("{}: no installPath", key));
                continue;
            }
        };
        if !install.is_dir() {
            errs.push(format!(
                "{}: installPath missing {}",
                key,
                install.display()
            ));
            continue;
        }
        let spec = SourceSpec {
            id: format!("plugin:{}/{}@{}", marketplace, name, version),
            root: install.join("skills"),
            kind: crate::config::SourceKind::Dir,
            layer: Layer::Plugin,
        };
        let (mut found, mut plugin_errs) = scan_skill_dir(&spec);
        for r in &mut found {
            r.version = Some(version.clone());
        }
        recs.extend(found);
        errs.append(&mut plugin_errs);
    }

    recs.sort_by(|a, b| a.name.cmp(&b.name).then(a.source_id.cmp(&b.source_id)));
    (recs, errs)
}

/// Find repos that carry both AGENTS.md and CLAUDE.md.
pub fn scan_project_docs(roots: &[PathBuf], max_depth: usize) -> Vec<crate::model::ProjectDoc> {
    let mut docs = Vec::new();
    for root in roots {
        if !root.is_dir() {
            continue;
        }
        for entry in walkdir::WalkDir::new(root)
            .max_depth(max_depth)
            .into_iter()
            .filter_entry(|e| {
                let n = e.file_name().to_string_lossy();
                n != "node_modules" && n != ".git" && n != "target"
            })
            .filter_map(Result::ok)
        {
            if !entry.file_type().is_dir() {
                continue;
            }
            let dir = entry.path();
            let present: Vec<&str> = crate::model::DOC_NAMES
                .iter()
                .copied()
                .filter(|name| dir.join(name).is_file())
                .collect();
            if present.len() < 2 {
                continue;
            }
            let opt = |name: &str| {
                let path = dir.join(name);
                if path.is_file() {
                    Some(path)
                } else {
                    None
                }
            };
            docs.push(crate::model::ProjectDoc {
                repo: dir.to_path_buf(),
                agents_md: opt("AGENTS.md"),
                claude_md: opt("CLAUDE.md"),
                cursorrules: opt(".cursorrules"),
                windsurfrules: opt(".windsurfrules"),
            });
        }
    }
    docs.sort_by(|a, b| a.repo.cmp(&b.repo));
    docs
}

/// Same as `scan_skill_dir`, but reuses records whose directory fingerprint is unchanged.
pub fn scan_skill_dir_cached(
    source: &SourceSpec,
    cache: &ScanCache,
) -> (Vec<SkillRecord>, Vec<String>, CacheStats) {
    let (records, errors) = scan_skill_dir(source);
    let mut stats = CacheStats::default();
    let mut out = Vec::with_capacity(records.len());

    for record in records {
        if record.broken || !record.path.is_dir() {
            out.push(record);
            continue;
        }
        let canonical = record
            .path
            .canonicalize()
            .unwrap_or_else(|_| record.path.clone());
        let key = format!("v2|{}|{}", source.id, canonical.display());
        let fingerprint = fingerprint_dir(&record.path);
        match cache.lookup(&key, &fingerprint) {
            Some(mut cached) => {
                cached.source_id = source.id.clone();
                cached.version = record.version.clone();
                stats.hits += 1;
                out.push(cached);
            }
            None => {
                cache.store(&key, &fingerprint, &record);
                stats.misses += 1;
                out.push(record);
            }
        }
    }
    (out, errors, stats)
}

pub fn scan_skill_dir(source: &SourceSpec) -> (Vec<SkillRecord>, Vec<String>) {
    let mut recs = Vec::new();
    let mut errs = Vec::new();

    for root in expand_roots(&source.root) {
        let entries = match fs::read_dir(&root) {
            Ok(e) => e,
            Err(e) => {
                errs.push(format!("{}: {}", root.display(), e));
                continue;
            }
        };

        for entry in entries.filter_map(Result::ok) {
            let entry_path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let is_symlink = fs::symlink_metadata(&entry_path)
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false);

            let (target, link_target) = if is_symlink {
                match resolve_symlink(&entry_path) {
                    Ok(t) => {
                        let lt = t.clone();
                        (t, Some(lt))
                    }
                    Err(e) => {
                        errs.push(format!("{}: {}", name, e));
                        continue;
                    }
                }
            } else {
                (entry_path.clone(), None)
            };

            if target.exists() && !target.is_dir() {
                continue;
            }

            if !target.exists() {
                recs.push(SkillRecord {
                    name,
                    source_id: source.id.clone(),
                    path: target,
                    entry_path,
                    is_symlink,
                    link_target,
                    broken: true,
                    description: String::new(),
                    desc_chars: 0,
                    content_hash: String::new(),
                    keywords: Vec::new(),
                    mtime: 0.0,
                    version: None,
                });
                continue;
            }

            let skill_md = target.join("SKILL.md");
            if !skill_md.is_file() {
                errs.push(format!("{}: missing SKILL.md", name));
                continue;
            }

            let description = read_description(&skill_md);
            let mtime = fs::metadata(&target)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                // Millisecond precision: sub-ms digits do not survive a JSON
                // round-trip reliably and nothing here needs them (mtime only
                // orders the listing-budget heuristic).
                .map(|d| (d.as_secs_f64() * 1000.0).round() / 1000.0)
                .unwrap_or(0.0);

            recs.push(SkillRecord {
                name,
                source_id: source.id.clone(),
                path: target.clone(),
                entry_path,
                is_symlink,
                link_target,
                broken: false,
                desc_chars: description.chars().count(),
                description,
                content_hash: hash_skill_dir(&target),
                keywords: read_keywords(&skill_md),
                mtime,
                version: None,
            });
        }
    }

    let mut unique: std::collections::BTreeMap<String, SkillRecord> =
        std::collections::BTreeMap::new();
    for record in recs {
        match unique.get(&record.name) {
            Some(existing) if existing.mtime >= record.mtime => {
                errs.push(format!(
                    "{}: multiple versions across roots ({} shadowed by {})",
                    record.name,
                    record.path.display(),
                    existing.path.display()
                ));
            }
            Some(_) => {
                errs.push(format!(
                    "{}: multiple versions across roots, kept newest {}",
                    record.name,
                    record.path.display()
                ));
                unique.insert(record.name.clone(), record);
            }
            None => {
                unique.insert(record.name.clone(), record);
            }
        }
    }
    let recs: Vec<SkillRecord> = unique.into_values().collect();
    (recs, errs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(tag: &str) -> Self {
            let p = std::env::temp_dir().join(format!("hubscan{}_{}", tag, std::process::id()));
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

    fn make_skill(root: &Path, name: &str, desc: &str, body: &str) -> PathBuf {
        let d = root.join(name);
        fs::create_dir_all(&d).unwrap();
        fs::write(
            d.join("SKILL.md"),
            format!(
                "---\nname: {}\ndescription: {}\n---\n{}\n",
                name, desc, body
            ),
        )
        .unwrap();
        d
    }

    fn src(root: &Path) -> SourceSpec {
        SourceSpec {
            id: "t".into(),
            root: root.to_path_buf(),
            kind: crate::config::SourceKind::Dir,
            layer: Layer::Personal,
        }
    }

    #[cfg(unix)]
    fn symlink_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
        std::os::unix::fs::symlink(src, dst)
    }
    #[cfg(windows)]
    fn symlink_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
        std::os::windows::fs::symlink_dir(src, dst)
    }
    #[cfg(unix)]
    fn symlink_file(src: &Path, dst: &Path) -> std::io::Result<()> {
        std::os::unix::fs::symlink(src, dst)
    }
    #[cfg(windows)]
    fn symlink_file(src: &Path, dst: &Path) -> std::io::Result<()> {
        std::os::windows::fs::symlink_file(src, dst)
    }

    // Windows only permits symlinks with Developer Mode or admin rights; skip the
    // test there rather than failing on an environment limitation.
    macro_rules! link_or_skip {
        ($res:expr) => {
            if let Err(e) = $res {
                #[cfg(windows)]
                {
                    eprintln!("skipping: cannot create symlink here: {e}");
                    return;
                }
                #[cfg(unix)]
                panic!("symlink failed: {e}");
            }
        };
    }

    #[test]
    fn finds_plain_skills() {
        let t = Tmp::new("plain");
        make_skill(t.path(), "alpha", "does alpha", "b");
        let (recs, errs) = scan_skill_dir(&src(t.path()));
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].name, "alpha");
        assert!(!recs[0].is_symlink);
        assert_eq!(recs[0].description, "does alpha");
        assert_eq!(recs[0].desc_chars, 10);
        assert!(errs.is_empty());
    }

    #[test]
    fn symlink_is_resolved_and_not_broken() {
        let t = Tmp::new("link");
        let target = make_skill(t.path(), "real", "real one", "b");
        link_or_skip!(symlink_dir(&target, &t.path().join("linked")));
        let (recs, _) = scan_skill_dir(&src(t.path()));
        let linked = recs.iter().find(|r| r.name == "linked").unwrap();
        assert!(linked.is_symlink);
        assert_eq!(
            linked.link_target.as_ref().unwrap().canonicalize().unwrap(),
            target.canonicalize().unwrap()
        );
        assert!(!linked.broken);
    }

    #[test]
    fn broken_symlink_is_recorded_not_skipped() {
        let t = Tmp::new("broken");
        link_or_skip!(symlink_dir(
            &t.path().join("gone"),
            &t.path().join("deadeye")
        ));
        let (recs, _) = scan_skill_dir(&src(t.path()));
        let dead = recs.iter().find(|r| r.name == "deadeye").unwrap();
        assert!(dead.broken);
        assert_eq!(dead.description, "");
    }

    #[test]
    fn dir_without_skill_md_goes_to_errors() {
        let t = Tmp::new("half");
        fs::create_dir_all(t.path().join("half-installed")).unwrap();
        let (recs, errs) = scan_skill_dir(&src(t.path()));
        assert!(recs.is_empty());
        assert_eq!(errs.len(), 1);
        assert!(errs[0].contains("half-installed"));
    }

    #[test]
    fn symlink_cycle_terminates() {
        let t = Tmp::new("cycle");
        let a = t.path().join("cycle-a");
        let b = t.path().join("cycle-b");
        link_or_skip!(symlink_dir(&b, &a));
        link_or_skip!(symlink_dir(&a, &b));
        let (_, errs) = scan_skill_dir(&src(t.path()));
        assert!(
            errs.iter().any(|e| e.contains("cycle")),
            "errors: {:?}",
            errs
        );
    }

    #[test]
    fn non_utf8_skill_md_does_not_crash() {
        let t = Tmp::new("latin");
        let d = t.path().join("latin");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("SKILL.md"), b"---\ndescription: caf\xe9\n---\n").unwrap();
        let (recs, _) = scan_skill_dir(&src(t.path()));
        assert_eq!(recs.len(), 1);
    }

    #[test]
    fn plain_files_are_ignored_not_errors() {
        let t = Tmp::new("files");
        fs::write(t.path().join(".DS_Store"), b"x").unwrap();
        fs::write(t.path().join("archive.zip"), b"x").unwrap();
        let (recs, errs) = scan_skill_dir(&src(t.path()));
        assert!(recs.is_empty());
        assert!(errs.is_empty(), "errs: {:?}", errs);
    }

    #[test]
    fn hash_includes_the_skill_name() {
        let t = Tmp::new("hashname");
        let a = make_skill(t.path(), "a", "x", "b");
        let b = make_skill(t.path(), "b", "x", "b");
        assert_ne!(hash_skill_dir(&a), hash_skill_dir(&b));
    }

    #[test]
    fn changed_body_changes_hash() {
        let t = Tmp::new("hashbody");
        let a = make_skill(t.path(), "a", "x", "one");
        let h1 = hash_skill_dir(&a);
        make_skill(t.path(), "a", "x", "two");
        assert_ne!(h1, hash_skill_dir(&a));
    }

    #[test]
    fn block_scalar_description_is_joined() {
        let t = Tmp::new("blockdesc");
        let p = t.path().join("SKILL.md");
        fs::write(&p, "---\ndescription: |\n  line one\n  line two\n---\n").unwrap();
        assert_eq!(read_description(&p), "line one line two");
    }

    #[test]
    fn keywords_come_from_triggers_and_tags() {
        let t = Tmp::new("keywords");
        let d = t.path().join("kw");
        fs::create_dir_all(&d).unwrap();
        fs::write(
            d.join("SKILL.md"),
            "---\nname: kw\ndescription: d\ntriggers: [review, diff]\ntags:\n  - rust\n  - cli\n---\nbody\n",
        )
        .unwrap();
        let (recs, _) = scan_skill_dir(&src(t.path()));
        assert_eq!(recs[0].keywords, vec!["cli", "diff", "review", "rust"]);
    }

    #[test]
    fn folded_scalar_description_is_joined() {
        let t = Tmp::new("folddesc");
        let p = t.path().join("SKILL.md");
        fs::write(&p, "---\ndescription: >\n  folded a\n  folded b\n---\n").unwrap();
        assert_eq!(read_description(&p), "folded a folded b");
    }

    #[test]
    fn hash_covers_non_markdown_files() {
        let t = Tmp::new("hashsh");
        let a = make_skill(t.path(), "a", "x", "same");
        fs::write(a.join("run.sh"), "echo v1").unwrap();
        let b = make_skill(t.path(), "b", "x", "same");
        fs::write(b.join("run.sh"), "echo DIFFERENT").unwrap();
        // identical SKILL.md content differs only by name; normalise by rewriting
        fs::write(a.join("SKILL.md"), "---\ndescription: x\n---\nsame\n").unwrap();
        fs::write(b.join("SKILL.md"), "---\ndescription: x\n---\nsame\n").unwrap();
        assert_ne!(hash_skill_dir(&a), hash_skill_dir(&b));
    }

    #[test]
    fn symlinked_skill_md_is_hashed_not_empty() {
        let t = Tmp::new("hashlink");
        let a = make_skill(t.path(), "a", "x", "body-a");
        let b = make_skill(t.path(), "b", "x", "body-b");
        let link_dir = t.path().join("linked");
        fs::create_dir_all(&link_dir).unwrap();
        link_or_skip!(symlink_file(
            &a.join("SKILL.md"),
            &link_dir.join("SKILL.md")
        ));
        let h = hash_skill_dir(&link_dir);
        assert_ne!(
            h,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_ne!(h, hash_skill_dir(&b));
    }

    #[test]
    fn second_cached_scan_is_all_hits() {
        let t = Tmp::new("cachehit");
        make_skill(t.path(), "alpha", "desc", "b");
        let db = t.path().join("cache.sqlite");
        let cache = crate::store::ScanCache::open(&db).unwrap();
        let (first, _, s1) = scan_skill_dir_cached(&src(t.path()), &cache);
        assert_eq!(s1.misses, 1);
        assert_eq!(s1.hits, 0);
        let (second, _, s2) = scan_skill_dir_cached(&src(t.path()), &cache);
        assert_eq!(s2.hits, 1);
        assert_eq!(s2.misses, 0);
        assert_eq!(first, second);
    }

    #[test]
    fn changing_a_file_invalidates_the_cache_entry() {
        let t = Tmp::new("cachestale");
        let dir = make_skill(t.path(), "alpha", "desc", "b");
        let cache = crate::store::ScanCache::open(&t.path().join("c.sqlite")).unwrap();
        scan_skill_dir_cached(&src(t.path()), &cache);
        fs::write(dir.join("extra.md"), "more content").unwrap();
        let (_, _, stats) = scan_skill_dir_cached(&src(t.path()), &cache);
        assert_eq!(stats.misses, 1);
        assert_eq!(stats.hits, 0);
    }

    #[test]
    fn same_name_across_roots_is_deduped_to_one() {
        let t = Tmp::new("roots");
        let r1 = t.path().join("root1");
        let r2 = t.path().join("root2");
        fs::create_dir_all(&r1).unwrap();
        fs::create_dir_all(&r2).unwrap();
        make_skill(&r1, "dup", "old", "b");
        std::thread::sleep(std::time::Duration::from_millis(20));
        make_skill(&r2, "dup", "new", "b");
        let mut pattern = t.path().to_path_buf();
        pattern.push("root*");
        let spec = SourceSpec {
            id: "multi".into(),
            root: pattern,
            kind: crate::config::SourceKind::Dir,
            layer: Layer::Tool,
        };
        let (recs, errs) = scan_skill_dir(&spec);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].description, "new");
        assert!(errs.iter().any(|e| e.contains("multiple versions")));
    }

    #[test]
    fn description_empty_without_frontmatter() {
        let t = Tmp::new("nodesc");
        let p = t.path().join("SKILL.md");
        fs::write(&p, "# hi\n").unwrap();
        assert_eq!(read_description(&p), "");
    }
}

#[cfg(test)]
mod plugin_tests {
    use super::*;
    use crate::config::SourceKind;
    use std::fs;

    fn build_plugin(base: &Path, version: &str, skill: &str, desc: &str) -> PathBuf {
        let d = base
            .join("pm-skills")
            .join("product-manager-skills")
            .join(version);
        let sk = d.join("skills").join(skill);
        fs::create_dir_all(&sk).unwrap();
        fs::write(
            sk.join("SKILL.md"),
            format!("---\nname: {}\ndescription: {}\n---\n", skill, desc),
        )
        .unwrap();
        d
    }

    fn tmp(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("hubplug{}_{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn uses_install_path_from_installed_json() {
        let t = tmp("inst");
        let cache = t.join("cache");
        fs::create_dir_all(&cache).unwrap();
        build_plugin(&cache, "0.1", "write-prd", "old");
        let new = build_plugin(&cache, "0.2", "write-prd", "new");
        let j = t.join("installed_plugins.json");
        fs::write(
            &j,
            serde_json::json!({
                "version": 2,
                "plugins": { "product-manager-skills@pm-skills": [
                    { "installPath": new.to_string_lossy(), "version": "0.2" } ] }
            })
            .to_string(),
        )
        .unwrap();

        let (recs, _) = scan_plugin_cache(&cache, &j);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].description, "new");
        assert_eq!(recs[0].version.as_deref(), Some("0.2"));
        assert_eq!(
            recs[0].source_id,
            "plugin:pm-skills/product-manager-skills@0.2"
        );
        let _ = SourceKind::Dir;
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn missing_install_path_is_an_error_not_a_crash() {
        let t = tmp("missing");
        let cache = t.join("cache");
        fs::create_dir_all(&cache).unwrap();
        let j = t.join("installed_plugins.json");
        fs::write(&j, serde_json::json!({
            "version": 2,
            "plugins": { "gone@mp": [ { "installPath": t.join("nope").to_string_lossy(), "version": "1" } ] }
        }).to_string()).unwrap();

        let (recs, errs) = scan_plugin_cache(&cache, &j);
        assert!(recs.is_empty());
        assert_eq!(errs.len(), 1);
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn missing_installed_json_returns_error() {
        let t = tmp("nojson");
        let (recs, errs) = scan_plugin_cache(&t, &t.join("absent.json"));
        assert!(recs.is_empty());
        assert!(!errs.is_empty());
        fs::remove_dir_all(&t).unwrap();
    }
}
