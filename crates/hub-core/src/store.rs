use crate::model::SkillRecord;
use rusqlite::{params, Connection};
use std::path::Path;
use walkdir::WalkDir;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CacheStats {
    pub hits: usize,
    pub misses: usize,
}

pub struct ScanCache {
    conn: Connection,
}

impl ScanCache {
    pub fn open(db: &Path) -> Result<Self, String> {
        if let Some(parent) = db.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let conn = Connection::open(db).map_err(|e| e.to_string())?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS skill_cache (
                 path_key TEXT PRIMARY KEY,
                 fingerprint TEXT NOT NULL,
                 record_json TEXT NOT NULL
             );",
        )
        .map_err(|e| e.to_string())?;
        Ok(ScanCache { conn })
    }

    pub fn lookup(&self, key: &str, fingerprint: &str) -> Option<SkillRecord> {
        let mut stmt = self
            .conn
            .prepare("SELECT record_json FROM skill_cache WHERE path_key = ?1 AND fingerprint = ?2")
            .ok()?;
        let mut rows = stmt.query(params![key, fingerprint]).ok()?;
        let row = rows.next().ok()??;
        let json: String = row.get(0).ok()?;
        serde_json::from_str(&json).ok()
    }

    pub fn store(&self, key: &str, fingerprint: &str, record: &SkillRecord) {
        let Ok(json) = serde_json::to_string(record) else {
            return;
        };
        let _ = self.conn.execute(
            "INSERT INTO skill_cache (path_key, fingerprint, record_json)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(path_key) DO UPDATE SET fingerprint = ?2, record_json = ?3",
            params![key, fingerprint, json],
        );
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn len(&self) -> usize {
        self.conn
            .query_row("SELECT COUNT(*) FROM skill_cache", [], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap_or(0) as usize
    }

    pub fn clear(&self) {
        let _ = self.conn.execute("DELETE FROM skill_cache", []);
    }
}

/// Cheap identity of a skill directory: file count, total bytes, newest mtime.
/// Stat-only — it never reads file contents, so it is safe to run on every scan.
pub fn fingerprint_dir(dir: &Path) -> String {
    let mut count: u64 = 0;
    let mut total: u64 = 0;
    let mut newest: i128 = 0;
    for entry in WalkDir::new(dir)
        .follow_links(true)
        .into_iter()
        .filter_map(Result::ok)
    {
        let path = entry.path();
        if path == dir || !path.is_file() {
            continue;
        }
        let Ok(meta) = path.metadata() else { continue };
        count += 1;
        total += meta.len();
        if let Ok(modified) = meta.modified() {
            if let Ok(since) = modified.duration_since(std::time::UNIX_EPOCH) {
                newest = newest.max(since.as_nanos() as i128);
            }
        }
    }
    format!("{count}:{total}:{newest}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn tmp(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("hubstore{}_{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn rec(name: &str) -> SkillRecord {
        SkillRecord {
            name: name.into(),
            source_id: "agents".into(),
            path: PathBuf::from("/x"),
            entry_path: PathBuf::from("/x"),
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

    #[test]
    fn fingerprint_changes_when_content_size_changes() {
        let t = tmp("fp");
        let d = t.join("skill");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("SKILL.md"), "abc").unwrap();
        let a = fingerprint_dir(&d);
        fs::write(d.join("SKILL.md"), "abcdef").unwrap();
        assert_ne!(a, fingerprint_dir(&d));
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn fingerprint_is_stable_when_nothing_changes() {
        let t = tmp("fp2");
        let d = t.join("skill");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("SKILL.md"), "abc").unwrap();
        assert_eq!(fingerprint_dir(&d), fingerprint_dir(&d));
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn cache_hit_returns_record_and_miss_does_not() {
        let t = tmp("cache");
        let cache = ScanCache::open(&t.join("db.sqlite")).unwrap();
        cache.store("/k", "fp1", &rec("a"));
        assert_eq!(cache.lookup("/k", "fp1").unwrap().name, "a");
        assert!(cache.lookup("/k", "fp2").is_none());
        assert!(cache.lookup("/other", "fp1").is_none());
        assert_eq!(cache.len(), 1);
        fs::remove_dir_all(&t).unwrap();
    }

    #[test]
    fn storing_same_key_updates_the_row() {
        let t = tmp("update");
        let cache = ScanCache::open(&t.join("db.sqlite")).unwrap();
        cache.store("/k", "fp1", &rec("old"));
        cache.store("/k", "fp2", &rec("new"));
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.lookup("/k", "fp2").unwrap().name, "new");
        assert!(cache.lookup("/k", "fp1").is_none());
        fs::remove_dir_all(&t).unwrap();
    }
}
