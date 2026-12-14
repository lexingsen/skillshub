use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkillRecord {
    pub name: String,
    pub source_id: String,
    pub path: PathBuf,
    pub entry_path: PathBuf,
    pub is_symlink: bool,
    pub link_target: Option<PathBuf>,
    pub broken: bool,
    pub description: String,
    pub desc_chars: usize,
    pub content_hash: String,
    pub mtime: f64,
    pub version: Option<String>,
    #[serde(default)]
    pub keywords: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Edge {
    pub kind: String,
    pub src: String,
    pub dst: String,
    pub skill: String,
}

/// Docs a repo may keep in sync. Two or more present means the repo is checked.
pub const DOC_NAMES: [&str; 4] = ["AGENTS.md", "CLAUDE.md", ".cursorrules", ".windsurfrules"];

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ProjectDoc {
    pub repo: PathBuf,
    pub agents_md: Option<PathBuf>,
    pub claude_md: Option<PathBuf>,
    #[serde(default)]
    pub cursorrules: Option<PathBuf>,
    #[serde(default)]
    pub windsurfrules: Option<PathBuf>,
}
