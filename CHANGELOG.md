# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-14

First public release.

### Added

- **Local registry** — publish a skill directory as a versioned package, browse packages, install by version, uninstall per agent.
- **Multi-agent distribution** — copy a package into `.agents/skills`, `.claude/skills`, `.cline/skills`, `.windsurf/skills` or `.cursor/skills`.
- **Read-only inventory** — scan every skill source on the machine and report where each skill lives, which agents can see it, and how it got there (symlink, copy, plugin).
- **Seven health checks** — broken links, duplicates, drifted copies, doc drift across `AGENTS.md` / `CLAUDE.md` / `.cursorrules` / `.windsurfrules`, lock-file mismatch, listing-budget pressure, and stale compiled copies.
- **Third-party marketplaces** — add a Claude Code `marketplace.json` by URL or `owner/repo`, sync its package list, install from it, and toggle or remove sources. Optional scheduled sync, HTTP timeout and proxy.
- **Reconcile** — turn identical duplicate copies into symlinks, converge project docs onto one truth with a diff preview, mark intentional divergence, and undo any write from a backup log.
- **Compile** — copy a skill into Cline, Windsurf and Cursor with description/token validation; render Cursor, Cline and Windsurf rule files, splitting long Windsurf rules instead of truncating.
- **Local marketplace generation** — produce `.claude-plugin/marketplace.json` and plugin folders from the registry.
- **Offline report** — `skillhub map --html` writes a self-contained, searchable HTML page.
- **Unpublish** — delete a version or a whole package from the registry, from the CLI or the console.
- **Searchable triggers** — `triggers` and `tags` from `SKILL.md` frontmatter participate in search.
- **Web console** — a Tencent Cloud–style console built on React and tea-component, with a fixed header and sidebar, a working search, and separate detail pages for skills and packages.
- **Bilingual UI and themes** — English and 简体中文, plus light and dark themes, switchable under Settings and remembered per browser.
- **Single binary** — `skillhub serve` starts the console; `map`, `doctor`, `publish`, `install` and `packages` work from the same executable.
- **Optional `config.toml`** — set the port, extra scan sources, project roots and default install targets.
- **Incremental scans** — stat-only fingerprints with a SQLite cache, so unchanged skills are not re-read.
- **Platforms** — macOS (Apple Silicon and Intel), Linux x86_64, Windows x86_64.
- **Tests** — 116 unit tests, 9 HTTP API integration tests, 8 CLI integration tests and 8 frontend tests.

### Changed

- Renamed the CLI binary to `skillhub`; `skillhub-server` remains as a thin wrapper for development.

[Unreleased]: https://github.com/lexingsen/skillshub/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/lexingsen/skillshub/releases/tag/v0.1.0
