use crate::scan::{hash_skill_dir, read_description};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const SKILL_TARGETS: [(&str, &str, usize); 3] = [
    ("cline", ".cline/skills", 1024),
    ("windsurf", ".codeium/windsurf/skills", usize::MAX),
    ("cursor", ".cursor/skills", usize::MAX),
];

const MAX_SKILL_TOKENS: usize = 5000;
const WINDSURF_MAX_CHARS: usize = 12_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CompiledEntry {
    pub source: PathBuf,
    pub source_hash: String,
    pub dest: PathBuf,
    pub compiled_at: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompileOutcome {
    pub name: String,
    pub written: Vec<PathBuf>,
}

fn manifest_path(home: &Path) -> PathBuf {
    home.join(".skill-hub/compiled.json")
}

pub fn load_manifest(home: &Path) -> Vec<CompiledEntry> {
    fs::read_to_string(manifest_path(home))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_manifest(home: &Path, entries: &[CompiledEntry]) -> Result<(), String> {
    let path = manifest_path(home);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(
        path,
        serde_json::to_string_pretty(entries).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

/// Copy a skill into every requested agent directory, refusing invalid input
/// instead of silently rewriting it.
pub fn compile_skills(
    home: &Path,
    source: &Path,
    targets: &[String],
    now: &str,
) -> Result<CompileOutcome, String> {
    let skill_md = source.join("SKILL.md");
    if !skill_md.is_file() {
        return Err(format!("{} has no SKILL.md", source.display()));
    }
    let dir_name = source
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .ok_or_else(|| "cannot derive a skill name from the path".to_string())?;
    let description = read_description(&skill_md);
    let desc_chars = description.chars().count();
    let text = fs::read_to_string(&skill_md).map_err(|e| e.to_string())?;
    let tokens = text.chars().count() / 4;
    if tokens >= MAX_SKILL_TOKENS {
        return Err(format!(
            "SKILL.md is about {tokens} tokens; the limit is {MAX_SKILL_TOKENS}"
        ));
    }
    if !is_valid_name(&dir_name) {
        return Err(format!(
            "skill name {dir_name:?} must use letters, digits, - or _"
        ));
    }

    let specs: Vec<&(&str, &str, usize)> = targets
        .iter()
        .map(|id| {
            SKILL_TARGETS
                .iter()
                .find(|(target, _, _)| target == id)
                .ok_or_else(|| format!("unknown compile target: {id}"))
        })
        .collect::<Result<_, _>>()?;
    if specs.is_empty() {
        return Err("no compile targets given".into());
    }
    for (id, _, max_chars) in &specs {
        if desc_chars > *max_chars {
            return Err(format!(
                "{id}: description is {desc_chars} chars; the limit is {max_chars}"
            ));
        }
    }

    let hash = hash_skill_dir(source);
    let mut written = Vec::new();
    let mut entries = load_manifest(home);
    for (_, rel, _) in &specs {
        let dest = home.join(rel).join(&dir_name);
        if dest.exists() {
            fs::remove_dir_all(&dest).map_err(|e| e.to_string())?;
        }
        copy_tree(source, &dest)?;
        entries.retain(|e| e.dest != dest);
        entries.push(CompiledEntry {
            source: source
                .canonicalize()
                .unwrap_or_else(|_| source.to_path_buf()),
            source_hash: hash.clone(),
            dest: dest.clone(),
            compiled_at: now.to_string(),
        });
        written.push(dest);
    }
    save_manifest(home, &entries)?;
    Ok(CompileOutcome {
        name: dir_name,
        written,
    })
}

fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        && !name.starts_with('.')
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

/// Compiled directories whose source changed or disappeared since compilation.
pub fn stale_compiled(home: &Path) -> Vec<(PathBuf, String)> {
    load_manifest(home)
        .into_iter()
        .filter_map(|entry| {
            if !entry.dest.is_dir() {
                return Some((entry.dest, "compiled copy is missing".to_string()));
            }
            if !entry.source.is_dir() {
                return Some((entry.dest, "source is missing".to_string()));
            }
            let current = hash_skill_dir(&entry.source);
            if current != entry.source_hash {
                Some((entry.dest, "source changed since compilation".to_string()))
            } else {
                None
            }
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Cursor,
    Cline,
    Windsurf,
}

impl Dialect {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "cursor" => Some(Dialect::Cursor),
            "cline" => Some(Dialect::Cline),
            "windsurf" => Some(Dialect::Windsurf),
            _ => None,
        }
    }

    fn subdir(&self) -> &'static str {
        match self {
            Dialect::Cursor => ".cursor/rules",
            Dialect::Cline => ".clinerules",
            Dialect::Windsurf => ".windsurf/rules",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuleOptions {
    pub name: String,
    pub description: String,
    pub globs: String,
    pub trigger: String,
    pub always_apply: bool,
}

impl Default for RuleOptions {
    fn default() -> Self {
        RuleOptions {
            name: "rules".into(),
            description: String::new(),
            globs: "**/*".into(),
            trigger: "manual".into(),
            always_apply: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderedRule {
    pub filename: String,
    pub content: String,
}

fn strip_frontmatter(markdown: &str) -> String {
    if let Some(rest) = markdown.strip_prefix("---\n") {
        if let Some(end) = rest.find("\n---") {
            return rest[end + 4..].trim_start().to_string();
        }
    }
    markdown.to_string()
}

/// Render a markdown rule file into the dialect's frontmatter format.
/// Windsurf output is split on headings when it would exceed 12,000 chars.
pub fn render_rule(dialect: Dialect, markdown: &str, opts: &RuleOptions) -> Vec<RenderedRule> {
    let body = strip_frontmatter(markdown);
    match dialect {
        Dialect::Cursor => vec![RenderedRule {
            filename: format!("{}.mdc", opts.name),
            content: format!(
                "---\ndescription: {}\nglobs: {}\nalwaysApply: {}\n---\n\n{}",
                opts.description, opts.globs, opts.always_apply, body
            ),
        }],
        Dialect::Cline => vec![RenderedRule {
            filename: format!("{}.md", opts.name),
            content: format!("---\npaths: {}\n---\n\n{}", opts.globs, body),
        }],
        Dialect::Windsurf => {
            let chunks = split_sections(&body, WINDSURF_MAX_CHARS);
            chunks
                .into_iter()
                .enumerate()
                .map(|(i, chunk)| RenderedRule {
                    filename: if i == 0 {
                        format!("{}.md", opts.name)
                    } else {
                        format!("{}-{}.md", opts.name, i + 1)
                    },
                    content: format!(
                        "---\ntrigger: {}\ndescription: {}\nglobs: {}\n---\n\n{}",
                        opts.trigger, opts.description, opts.globs, chunk
                    ),
                })
                .collect()
        }
    }
}

/// Split on `## ` headings, then on line boundaries if one section is too big.
fn split_sections(body: &str, limit: usize) -> Vec<String> {
    if body.chars().count() <= limit {
        return vec![body.to_string()];
    }
    let mut sections: Vec<String> = Vec::new();
    let mut current = String::new();
    for line in body.lines() {
        if line.starts_with("## ") && !current.trim().is_empty() {
            sections.push(std::mem::take(&mut current));
        }
        current.push_str(line);
        current.push('\n');
    }
    if !current.trim().is_empty() {
        sections.push(current);
    }

    let mut chunks = Vec::new();
    let mut buf = String::new();
    for section in sections {
        if !buf.is_empty() && buf.chars().count() + section.chars().count() > limit {
            chunks.push(std::mem::take(&mut buf));
        }
        if section.chars().count() > limit {
            if !buf.is_empty() {
                chunks.push(std::mem::take(&mut buf));
            }
            chunks.extend(split_lines(&section, limit));
        } else {
            buf.push_str(&section);
        }
    }
    if !buf.is_empty() {
        chunks.push(buf);
    }
    chunks
}

fn split_lines(text: &str, limit: usize) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut buf = String::new();
    for line in text.lines() {
        if !buf.is_empty() && buf.chars().count() + line.chars().count() + 1 > limit {
            chunks.push(std::mem::take(&mut buf));
        }
        buf.push_str(line);
        buf.push('\n');
    }
    if !buf.is_empty() {
        chunks.push(buf);
    }
    chunks
}

pub fn write_rules(
    project: &Path,
    dialect: Dialect,
    markdown: &str,
    opts: &RuleOptions,
) -> Result<Vec<PathBuf>, String> {
    let dir = project.join(dialect.subdir());
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut written = Vec::new();
    for rule in render_rule(dialect, markdown, opts) {
        let path = dir.join(&rule.filename);
        fs::write(&path, rule.content).map_err(|e| e.to_string())?;
        written.push(path);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(tag: &str) -> Self {
            let p = std::env::temp_dir().join(format!("hubcompile{}_{}", tag, std::process::id()));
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

    fn make_skill(root: &Path, name: &str, description: &str) -> PathBuf {
        let dir = root.join("src").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: {description}\n---\nbody\n"),
        )
        .unwrap();
        dir
    }

    fn targets() -> Vec<String> {
        vec!["cline".into(), "windsurf".into(), "cursor".into()]
    }

    #[test]
    fn compiles_into_all_targets_and_records_hashes() {
        let home = Tmp::new("all");
        let source = make_skill(home.path(), "demo", "d");
        let out = compile_skills(home.path(), &source, &targets(), "now").unwrap();
        assert_eq!(out.written.len(), 3);
        assert!(home.path().join(".cline/skills/demo/SKILL.md").is_file());
        assert!(home
            .path()
            .join(".codeium/windsurf/skills/demo/SKILL.md")
            .is_file());
        assert!(home.path().join(".cursor/skills/demo/SKILL.md").is_file());
        assert_eq!(load_manifest(home.path()).len(), 3);
        assert!(stale_compiled(home.path()).is_empty());
    }

    #[test]
    fn changing_the_source_marks_the_copy_stale() {
        let home = Tmp::new("stale");
        let source = make_skill(home.path(), "demo", "d");
        compile_skills(home.path(), &source, &["cline".into()], "now").unwrap();
        fs::write(
            source.join("SKILL.md"),
            "---\nname: demo\ndescription: d\n---\nnew\n",
        )
        .unwrap();
        let stale = stale_compiled(home.path());
        assert_eq!(stale.len(), 1);
        assert!(stale[0].1.contains("changed"));
    }

    #[test]
    fn rejects_a_description_over_the_cline_limit() {
        let home = Tmp::new("desc");
        let source = make_skill(home.path(), "demo", &"x".repeat(1025));
        let err = compile_skills(home.path(), &source, &["cline".into()], "now").unwrap_err();
        assert!(err.contains("cline"), "{err}");
        assert!(err.contains("1024"), "{err}");
    }

    #[test]
    fn rejects_an_oversized_skill_md() {
        let home = Tmp::new("tokens");
        let source = make_skill(home.path(), "demo", "d");
        let big = format!(
            "---\nname: demo\ndescription: d\n---\n{}",
            "x".repeat(20_001)
        );
        fs::write(source.join("SKILL.md"), big).unwrap();
        let err = compile_skills(home.path(), &source, &["cursor".into()], "now").unwrap_err();
        assert!(err.contains("tokens"), "{err}");
    }

    #[test]
    fn rejects_an_unknown_target() {
        let home = Tmp::new("target");
        let source = make_skill(home.path(), "demo", "d");
        assert!(compile_skills(home.path(), &source, &["nope".into()], "now").is_err());
    }

    #[test]
    fn cursor_and_cline_use_their_own_frontmatter() {
        let opts = RuleOptions {
            name: "house".into(),
            description: "team rules".into(),
            globs: "**/*.ts".into(),
            trigger: "glob".into(),
            always_apply: true,
        };
        let cursor = render_rule(Dialect::Cursor, "# Rules\nbody\n", &opts);
        assert_eq!(cursor.len(), 1);
        assert!(cursor[0].content.contains("alwaysApply: true"));
        assert!(cursor[0].content.contains("globs: **/*.ts"));

        let cline = render_rule(Dialect::Cline, "# Rules\nbody\n", &opts);
        assert!(cline[0].content.contains("paths: **/*.ts"));
        assert!(!cline[0].content.contains("description:"));
    }

    #[test]
    fn windsurf_splits_instead_of_truncating() {
        let opts = RuleOptions::default();
        let mut body = String::from("# Rules\n");
        for i in 0..40 {
            body.push_str(&format!("## Section {i}\n{}\n", "x".repeat(800)));
        }
        let rules = render_rule(Dialect::Windsurf, &body, &opts);
        assert!(rules.len() > 1, "expected a split, got {}", rules.len());
        let total: usize = rules
            .iter()
            .map(|r| r.content.matches("Section").count())
            .sum();
        assert_eq!(total, 40);
        for rule in &rules {
            assert!(rule.content.chars().count() < 12_000 + 300);
        }
    }

    #[test]
    fn writes_rules_into_the_project() {
        let home = Tmp::new("write");
        let project = home.path().join("proj");
        fs::create_dir_all(&project).unwrap();
        let written = write_rules(
            &project,
            Dialect::Cline,
            "# R\nbody\n",
            &RuleOptions::default(),
        )
        .unwrap();
        assert_eq!(written.len(), 1);
        assert!(project.join(".clinerules/rules.md").is_file());
    }
}
