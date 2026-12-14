# skill-hub

[![CI](https://github.com/lexingsen/skillshub/actions/workflows/ci.yml/badge.svg)](https://github.com/lexingsen/skillshub/actions/workflows/ci.yml)

A local skill marketplace and environment inspector for Claude Code–style agent skills.

One registry for your skills, one command to install them into every agent on your machine, a health report for everything already installed — and the repair commands to fix what the report finds.

![skill-hub console demo](docs/demo.gif)

> Status: early. Built and tested on macOS, Linux and Windows.

## What it does

- **Marketplace** — publish a skill folder, keep versions, browse the registry, install or uninstall per agent, delete a version or a whole package.
- **Multi-agent install** — copy one skill into `.agents/skills`, `.claude/skills`, `.cline/skills`, `.windsurf/skills` or `.cursor/skills`.
- **Local inspection** — scan every skill source, show where each skill lives, which agents can see it, and how it got there (symlink, copy, plugin). Search matches names, descriptions and `triggers` / `tags`.
- **Seven health checks** — broken links, duplicates, drifted copies, doc drift across `AGENTS.md` / `CLAUDE.md` / `.cursorrules` / `.windsurfrules`, lock-file mismatch, listing-budget pressure, and stale compiled copies.
- **Reconcile** — turn identical duplicate copies into symlinks, converge project docs onto one truth, and undo either operation from a backup log.
- **Compile** — copy a skill into Cline, Windsurf and Cursor with validation, or render Cursor / Cline / Windsurf rule files (Windsurf rules split at headings instead of truncating).
- **Publish a local marketplace** — generate `.claude-plugin/marketplace.json` plus plugin folders from the registry.
- **Offline report** — `skillhub map --html` writes one self-contained HTML file with search; no server or network needed.
- **Third-party marketplaces** — add any Claude Code `marketplace.json` by URL or `owner/repo`, sync it manually or on a schedule, install from it.
- **English and 简体中文** — the console follows your browser language; switch anytime under Settings. Light and dark themes live on the same page.

| Light | Dark |
|---|---|
| ![overview, light theme](docs/screenshot.png) | ![overview, dark theme](docs/screenshot-dark.png) |
| ![local skills](docs/screenshot-skills.png) | ![health checks](docs/screenshot-checks.png) |
| ![skill detail](docs/screenshot-detail.png) | ![settings, including 简体中文](docs/screenshot-settings.png) |

## Install

One-line install for macOS and Linux (verifies the release checksum, drops the binary in `~/.local/bin`):

```bash
curl -fsSL https://raw.githubusercontent.com/lexingsen/skillshub/main/install.sh | sh
```

`PREFIX=/usr/local/bin`, `SKILLHUB_VERSION=v0.1.0` and `SKILLHUB_REPO=owner/repo` are honoured.

Homebrew: the release checksums render a formula (`scripts/render-formula.sh`); drop it into a tap as `Formula/skill-hub.rb` and use `brew install lexingsen/tap/skill-hub`.

Windows (PowerShell):

```powershell
Expand-Archive skillhub-v0.1.0-x86_64-pc-windows-msvc.zip .
.\skillhub.exe serve
```

Or build from source. Requires Rust 1.75+, and `git` + `curl` on PATH:

```bash
git clone https://github.com/lexingsen/skillshub
cd skill-hub
cd web && npm ci && npm run build && cd ..
cargo install --path crates/hub-cli
```

One binary does everything: `skillhub serve` starts the console, the other subcommands run from the terminal. The web UI is embedded, so a release build needs no separate frontend step.

## Quick start

```bash
# web console (and CLI, same binary)
skillhub serve
open http://127.0.0.1:7070

# inspect
skillhub map                     # topology summary
skillhub map --html              # self-contained report
skillhub doctor                  # markdown health report

# publish and install
skillhub publish ./my-skill --version 0.1.0
skillhub install my-skill --to agents,claude
skillhub packages
skillhub unpublish my-skill --version 0.1.0

# fix what the report finds
skillhub reconcile link my-skill --from claude-personal --dry-run
skillhub reconcile sync-doc ~/code/app --truth CLAUDE.md --dry-run
skillhub undo <id>

# distribute
skillhub compile skills ./my-skill --to cline,windsurf,cursor
skillhub compile rules --project ~/code/app AGENTS.md --to windsurf
skillhub marketplace --out ~/skill-market
```

State lives in `~/.skill-hub/`:

```
~/.skill-hub/registry/<name>/<version>/   published skills
~/.skill-hub/sources.json                 third-party marketplaces
~/.skill-hub/cache.sqlite                 scan cache (fingerprints)
~/.skill-hub/undo.json                    reconcile history
~/.skill-hub/backups/<id>/                pre-change copies
~/.skill-hub/compiled.json                compiled skill manifests
~/.skill-hub/diverged.json                docs marked intentionally different
```

## Reconcile

`reconcile link` only replaces copies whose content hash matches the chosen truth; drifted copies are refused, so nothing is silently overwritten.

```bash
skillhub reconcile link code-review --from claude-personal --dry-run
skillhub reconcile link code-review --from claude-personal
# linked 1 dir(s); undo with: skillhub undo 1797233891-275
```

`sync-doc` previews the line and heading diff, then copies the truth over the other docs. `--all` walks every drifted repo under `projects` in `config.toml`; interactive runs confirm each repo, scripts pass `--yes`. Apply against `~/.skill-hub/backups` and revert with `skillhub undo <id>`.

```bash
skillhub reconcile sync-doc ~/code/app --truth AGENTS.md
skillhub reconcile sync-doc --all --truth AGENTS.md --yes
skillhub reconcile sync-doc ~/code/app --mark-diverged "generated, not hand-edited"
```

Marked repos stop appearing in the doc-drift check until `--unmark`.

## Compile

```bash
skillhub compile skills ./my-skill --to cline,windsurf,cursor
skillhub compile rules --project ~/code/app AGENTS.md --to cursor \
  --description "team conventions" --globs "**/*.ts" --always-apply
```

Skills are validated before copying: Cline descriptions are capped at 1024 chars, `SKILL.md` must stay under ~5k tokens, and the directory name must be a valid skill name. Invalid input is reported by field, never rewritten. Each compile is recorded in `compiled.json`; when the source changes, the **Compiled artifacts** check reports the stale copy.

Windsurf rules longer than 12,000 characters are split on `##` headings (then on line boundaries) into `name.md`, `name-2.md`, … — no content is dropped.

## Marketplace

```bash
skillhub marketplace --out ~/skill-market --name my-skills
# wrote ~/skill-market/.claude-plugin/marketplace.json
# next: claude plugin marketplace add ~/skill-market
```

The output root must be a real directory (Claude Code rejects symlinked marketplace roots). Packages installed from remote marketplaces are skipped unless `--include-remote` is passed.

## How scanning stays fast

Each skill directory is fingerprinted by file count, total bytes and newest mtime — stat-only, no file reads. Unchanged skills are reused from SQLite; only changed ones are re-read and hashed. A full scan of ~600 skills takes about 2 seconds warm.

## Language and theme

Open **Settings** (top bar or sidebar → System) to switch the interface between English and 简体中文, and between light and dark themes. The choice is stored in `localStorage` for this browser; the first visit follows your browser language.

![console in Chinese](docs/screenshot-zh.png)

## Configuration

Optional `~/.skill-hub/config.toml`. Every key is optional; a missing or invalid file falls back to defaults.

```toml
port = 7070                               # console port
sources = ["~/work/shared-skills"]        # extra directories to scan
projects = ["~/code"]                     # where to look for AGENTS.md / CLAUDE.md / rules
targets = ["agents", "claude"]            # default targets for `skillhub install`
listing_budget_tokens = 200000            # context window for the listing-budget check
listing_budget_fraction = 0.01            # share reserved for skill descriptions
http_timeout_secs = 30                    # marketplace fetch timeout
http_proxy = "http://127.0.0.1:7890"      # proxy for marketplace fetches
sync_interval_minutes = 60                # auto-sync enabled sources; 0 disables it
```

Command-line flags win over the file:

| Flag | Default | Meaning |
|---|---|---|
| `--home` | `$HOME` | Root to inspect (useful for tests) |
| `--port` | `7070` | Console port; binds `127.0.0.1` only |
| `--web` | embedded | Serve the UI from a directory instead of the binary |

## Supported agents

| id | directory |
|---|---|
| `agents` | `~/.agents/skills` |
| `claude` | `~/.claude/skills` |
| `cline` | `~/.cline/skills` |
| `windsurf` | `~/.codeium/windsurf/skills` |
| `cursor` | `~/.cursor/skills` |

## Security

- The HTTP server binds `127.0.0.1` and has no authentication; do not expose it.
- Scanning is read-only. Writes happen on publish/install/uninstall/unpublish, reconcile (symlink and doc changes), compile, and marketplace generation — always inside `~/.skill-hub`, an agent skills directory, the compiled targets, or the project directory you name.
- `reconcile` backs up every replaced path under `~/.skill-hub/backups/<id>/` and records an undo entry before returning.
- Uploads are capped at 20 MB; zip entries are extracted with path-traversal protection.
- Third-party sources are fetched with `curl` (falling back to a built-in HTTP client) and installed with `git clone` into a temp directory; only `http(s)`, `git@`, `file://` and absolute paths are accepted.

See [SECURITY.md](SECURITY.md) for the threat model.

## Development

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace         # 116 unit + 9 HTTP API + 8 CLI tests

cd web
npm ci
npm test                       # 8 frontend tests
npm run build
```

```
crates/hub-core     scanning, topology, checks, reconcile, compile, registry, marketplace
crates/hub-cli      skillhub CLI + serve
crates/hub-server   axum API + embedded SPA
web                 React + tea-component console
packaging           Homebrew formula template
scripts             release helpers
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, [RELEASING.md](RELEASING.md) for the release checklist, and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) for community expectations.

## License

MIT
