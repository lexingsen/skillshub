use clap::{Parser, Subcommand};
use hub_core::{
    api::collect, config::default_paths, reconcile::*, registry::Registry, report, settings::Config,
};
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(
    name = "skillhub",
    version,
    about = "Local skill marketplace and environment inspector"
)]
struct Cli {
    /// Override the home directory (defaults to $HOME)
    #[arg(long, global = true)]
    home: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

fn target_dir(home: &std::path::Path, id: &str) -> Option<PathBuf> {
    let rel = match id {
        "agents" => ".agents/skills",
        "claude" => ".claude/skills",
        "cline" => ".cline/skills",
        "windsurf" => ".codeium/windsurf/skills",
        "cursor" => ".cursor/skills",
        _ => return None,
    };
    Some(home.join(rel))
}

#[derive(Subcommand)]
enum Command {
    /// Print the skill topology summary
    Map {
        #[arg(long)]
        json: bool,
        /// Write a single self-contained HTML report
        #[arg(long)]
        html: bool,
        /// Output path for --html (default: skill-hub-report.html)
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Run the seven health checks
    Doctor {
        #[arg(long)]
        json: bool,
    },
    /// Start the web console
    Serve {
        #[arg(long)]
        port: Option<u16>,
        /// Serve the frontend from this directory instead of the embedded build
        #[arg(long)]
        web: Option<PathBuf>,
    },
    /// Publish a local skill directory into the registry
    Publish {
        path: PathBuf,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, default_value = "0.1.0")]
        version: String,
    },
    /// Install a published package into one or more agents
    Install {
        name: String,
        /// Comma-separated targets, e.g. agents,claude (default: config or agents,claude)
        #[arg(long)]
        to: Option<String>,
        #[arg(long)]
        version: Option<String>,
        #[arg(long)]
        force: bool,
    },
    /// List published packages
    Packages {
        #[arg(long)]
        json: bool,
    },
    /// Remove a package, or one version of it, from the local registry
    Unpublish {
        name: String,
        #[arg(long)]
        version: Option<String>,
    },
    /// Copy a skill into other agents, or render rules in another dialect
    Compile {
        #[command(subcommand)]
        action: CompileCommand,
    },
    /// Generate a Claude Code marketplace.json from the local registry
    Marketplace {
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value = "skill-hub")]
        name: String,
        /// Also include packages installed from remote marketplaces
        #[arg(long)]
        include_remote: bool,
    },
    /// Turn duplicate copies into symlinks, or converge AGENTS.md / CLAUDE.md
    Reconcile {
        #[command(subcommand)]
        action: ReconcileCommand,
    },
    /// Revert a reconcile operation by id
    Undo { id: String },
}

#[derive(Subcommand)]
enum CompileCommand {
    /// Copy a skill directory into Cline, Windsurf and Cursor skill directories
    Skills {
        /// Source skill directory (contains SKILL.md)
        source: PathBuf,
        #[arg(long, default_value = "cline,windsurf,cursor")]
        to: String,
    },
    /// Render a markdown rule file for another agent's rules directory
    Rules {
        /// Project directory that receives .cursor/rules, .clinerules or .windsurf/rules
        #[arg(long)]
        project: PathBuf,
        /// Markdown source, e.g. AGENTS.md
        source: PathBuf,
        #[arg(long, default_value = "cursor")]
        to: String,
        #[arg(long, default_value = "rules")]
        name: String,
        #[arg(long, default_value = "")]
        description: String,
        #[arg(long, default_value = "**/*")]
        globs: String,
        #[arg(long, default_value = "manual")]
        trigger: String,
        #[arg(long)]
        always_apply: bool,
    },
}

#[derive(Subcommand)]
enum ReconcileCommand {
    /// Replace duplicate copies with a symlink to one source of truth
    Link {
        name: String,
        /// Source id that holds the truth (e.g. claude-personal)
        #[arg(long)]
        from: String,
        #[arg(long)]
        dry_run: bool,
    },
    /// Copy one project doc over the others, or mark the divergence as intentional
    SyncDoc {
        /// Repository directory (omit with --all)
        repo: Option<PathBuf>,
        #[arg(long, default_value = "AGENTS.md")]
        truth: String,
        /// Apply to every drifted repo under the configured project roots
        #[arg(long)]
        all: bool,
        #[arg(long)]
        dry_run: bool,
        /// Skip the interactive confirmation
        #[arg(long)]
        yes: bool,
        /// Do not sync; record the divergence so doctor stops reporting it
        #[arg(long)]
        mark_diverged: Option<String>,
        /// Remove a previous intentional-divergence marker
        #[arg(long)]
        unmark: bool,
    },
}

fn scan(
    home: &std::path::Path,
    cfg: &Config,
) -> (
    hub_core::topology::Topology,
    Vec<hub_core::checks::CheckResult>,
    Vec<hub_core::model::ProjectDoc>,
) {
    let paths = default_paths(home).apply_config(cfg);
    collect(&paths)
}

fn main() -> std::process::ExitCode {
    let cli = Cli::parse();
    let home = cli.home.unwrap_or_else(dirs_home);
    let cfg = Config::load(&home);

    match cli.command {
        Command::Map { json, html, out } => {
            let (topology, checks, docs) = scan(&home, &cfg);
            if html {
                let path = out.unwrap_or_else(|| PathBuf::from("skill-hub-report.html"));
                if let Err(e) = std::fs::write(&path, hub_core::html::to_html(&topology, &checks)) {
                    eprintln!("cannot write {}: {e}", path.display());
                    return std::process::ExitCode::FAILURE;
                }
                println!("wrote {}", path.display());
            } else if json {
                let payload = report::to_json(&topology, &checks, &docs);
                println!("{}", serde_json::to_string_pretty(&payload).unwrap());
            } else {
                let broken = topology.skills.iter().filter(|s| s.broken).count();
                println!(
                    "skills={} edges={} broken={} scan_errors={}",
                    topology.skills.len(),
                    topology.edges.len(),
                    broken,
                    topology.scan_errors.len()
                );
            }
        }
        Command::Doctor { json } => {
            let (topology, checks, docs) = scan(&home, &cfg);
            if json {
                let payload = report::to_json(&topology, &checks, &docs);
                println!("{}", serde_json::to_string_pretty(&payload).unwrap());
            } else {
                print!("{}", report::to_markdown(&topology, &checks));
            }
        }
        Command::Serve { port, web } => {
            let port = port.or(cfg.port).unwrap_or(hub_server::DEFAULT_PORT);
            let rt = match tokio::runtime::Runtime::new() {
                Ok(rt) => rt,
                Err(e) => {
                    eprintln!("cannot start runtime: {e}");
                    return std::process::ExitCode::FAILURE;
                }
            };
            if let Err(e) = rt.block_on(hub_server::serve(home, port, web)) {
                eprintln!("server failed: {e}");
                return std::process::ExitCode::FAILURE;
            }
        }
        Command::Publish {
            path,
            name,
            version,
        } => {
            let registry = Registry::at(&home);
            match registry.publish_dir(&path, name.as_deref(), &version, &now_iso()) {
                Ok(meta) => println!(
                    "published {} {} ({} versions, latest={})",
                    meta.name,
                    version,
                    meta.versions.len(),
                    meta.latest
                ),
                Err(e) => {
                    eprintln!("publish failed: {e}");
                    return std::process::ExitCode::FAILURE;
                }
            }
        }
        Command::Install {
            name,
            to,
            version,
            force,
        } => {
            let to = to.unwrap_or_else(|| {
                if cfg.targets.is_empty() {
                    "agents,claude".to_string()
                } else {
                    cfg.targets.join(",")
                }
            });
            let registry = Registry::at(&home);
            let mut any = false;
            for id in to.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let Some(dir) = target_dir(&home, id) else {
                    eprintln!("unknown target: {id}");
                    return std::process::ExitCode::FAILURE;
                };
                match registry.install(&name, version.as_deref(), &dir, force) {
                    Ok(dest) => {
                        println!("installed {name} -> {}", dest.display());
                        any = true;
                    }
                    Err(e) => {
                        eprintln!("install into {id} failed: {e}");
                        return std::process::ExitCode::FAILURE;
                    }
                }
            }
            if !any {
                eprintln!("no targets given");
                return std::process::ExitCode::FAILURE;
            }
        }
        Command::Packages { json } => {
            let registry = Registry::at(&home);
            let packages = registry.list();
            if json {
                println!("{}", serde_json::to_string_pretty(&packages).unwrap());
            } else {
                for p in packages {
                    println!("{:<28} {:<10} {}", p.name, p.latest, p.description);
                }
            }
        }
        Command::Unpublish { name, version } => {
            let registry = Registry::at(&home);
            let result = match &version {
                Some(v) => registry.remove_version(&name, v),
                None => registry.remove_package(&name),
            };
            match result {
                Ok(()) => match version {
                    Some(v) => println!("removed {name} {v}"),
                    None => println!("removed {name}"),
                },
                Err(e) => {
                    eprintln!("unpublish failed: {e}");
                    return std::process::ExitCode::FAILURE;
                }
            }
        }
        Command::Compile { action } => match action {
            CompileCommand::Skills { source, to } => {
                let targets: Vec<String> = to
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                match hub_core::compile::compile_skills(&home, &source, &targets, &now_iso()) {
                    Ok(outcome) => {
                        for path in outcome.written {
                            println!("compiled {} -> {}", outcome.name, path.display());
                        }
                    }
                    Err(e) => {
                        eprintln!("compile failed: {e}");
                        return std::process::ExitCode::FAILURE;
                    }
                }
            }
            CompileCommand::Rules {
                project,
                source,
                to,
                name,
                description,
                globs,
                trigger,
                always_apply,
            } => {
                let Some(dialect) = hub_core::compile::Dialect::parse(&to) else {
                    eprintln!("unknown dialect: {to} (expected cursor, cline or windsurf)");
                    return std::process::ExitCode::FAILURE;
                };
                let markdown = match std::fs::read_to_string(&source) {
                    Ok(text) => text,
                    Err(e) => {
                        eprintln!("cannot read {}: {e}", source.display());
                        return std::process::ExitCode::FAILURE;
                    }
                };
                let opts = hub_core::compile::RuleOptions {
                    name,
                    description,
                    globs,
                    trigger,
                    always_apply,
                };
                match hub_core::compile::write_rules(&project, dialect, &markdown, &opts) {
                    Ok(written) => {
                        for path in written {
                            println!("wrote {}", path.display());
                        }
                    }
                    Err(e) => {
                        eprintln!("compile rules failed: {e}");
                        return std::process::ExitCode::FAILURE;
                    }
                }
            }
        },
        Command::Marketplace {
            out,
            name,
            include_remote,
        } => match hub_core::market::generate(&home, &out, &name, include_remote) {
            Ok(outcome) => {
                println!("wrote {}", outcome.manifest.display());
                for plugin in &outcome.plugins {
                    println!("  {plugin}");
                }
                for skipped in &outcome.skipped {
                    println!("  skipped {skipped}");
                }
                println!("next: claude plugin marketplace add {}", out.display());
            }
            Err(e) => {
                eprintln!("marketplace failed: {e}");
                return std::process::ExitCode::FAILURE;
            }
        },
        Command::Reconcile { action } => match action {
            ReconcileCommand::Link {
                name,
                from,
                dry_run,
            } => {
                let (topology, _, _) = scan(&home, &cfg);
                let plan = match plan_link(&topology, &name, &from) {
                    Ok(p) => p,
                    Err(e) => {
                        eprintln!("cannot link {name}: {e}");
                        return std::process::ExitCode::FAILURE;
                    }
                };
                println!("truth: {} ({from})", plan.truth.path.display());
                for rec in &plan.already_linked {
                    println!("  already linked: {}", rec.entry_path.display());
                }
                for rec in &plan.replace {
                    println!(
                        "  replace {} with a symlink to {}",
                        rec.entry_path.display(),
                        plan.truth.path.display()
                    );
                }
                if plan.replace.is_empty() {
                    println!("nothing to replace");
                } else if dry_run {
                    println!("dry run; nothing written");
                } else {
                    match apply_link(&home, &plan) {
                        Ok(outcome) => println!(
                            "linked {} dir(s); undo with: skillhub undo {}",
                            outcome.paths.len(),
                            outcome.id
                        ),
                        Err(e) => {
                            eprintln!("link failed: {e}");
                            return std::process::ExitCode::FAILURE;
                        }
                    }
                }
            }
            ReconcileCommand::SyncDoc {
                repo,
                truth,
                all,
                dry_run,
                yes,
                mark_diverged,
                unmark,
            } => {
                if let Err(e) = run_sync_doc(
                    &home,
                    &cfg,
                    repo,
                    &truth,
                    all,
                    dry_run,
                    yes,
                    mark_diverged,
                    unmark,
                ) {
                    eprintln!("sync-doc failed: {e}");
                    return std::process::ExitCode::FAILURE;
                }
            }
        },
        Command::Undo { id } => match UndoLog::at(&home).undo(&id) {
            Ok(paths) => {
                for path in paths {
                    println!("restored {}", path.display());
                }
            }
            Err(e) => {
                eprintln!("undo failed: {e}");
                return std::process::ExitCode::FAILURE;
            }
        },
    }
    std::process::ExitCode::SUCCESS
}

#[allow(clippy::too_many_arguments)]
fn run_sync_doc(
    home: &Path,
    cfg: &Config,
    repo: Option<PathBuf>,
    truth: &str,
    all: bool,
    dry_run: bool,
    yes: bool,
    mark: Option<String>,
    unmark: bool,
) -> Result<(), String> {
    if unmark {
        let repo = repo.ok_or("--unmark needs a repo")?;
        let removed = unmark_diverged(home, &repo)?;
        println!(
            "{} {}",
            repo.display(),
            if removed {
                "is no longer marked as diverged"
            } else {
                "was not marked as diverged"
            }
        );
        return Ok(());
    }
    if let Some(reason) = mark {
        let repo = repo.ok_or("--mark-diverged needs a repo")?;
        mark_diverged(home, &repo, &reason)?;
        println!(
            "marked {} as intentionally diverged: {reason}",
            repo.display()
        );
        return Ok(());
    }

    let repos: Vec<PathBuf> = if all {
        let paths = default_paths(home).apply_config(cfg);
        if paths.project_roots.is_empty() {
            return Err("--all needs projects = [...] in config.toml".into());
        }
        hub_core::scan::scan_project_docs(&paths.project_roots, 3)
            .into_iter()
            .map(|d| d.repo)
            .collect()
    } else {
        vec![repo.ok_or("pass a repo or --all")?]
    };
    if repos.is_empty() {
        return Err("no project docs found under the configured projects".into());
    }

    let mut applied = 0usize;
    for repo in repos {
        let plan = match plan_sync_doc(&repo, truth) {
            Ok(p) => p,
            Err(e) => {
                if all {
                    println!("skip {}: {e}", repo.display());
                    continue;
                }
                return Err(e);
            }
        };
        if plan.changed_lines == 0 {
            println!("{} is already in sync", repo.display());
            continue;
        }
        println!(
            "{}: {} line(s) differ, {} target(s) -> {}",
            repo.display(),
            plan.changed_lines,
            plan.targets.len(),
            truth
        );
        for heading in &plan.added_headings {
            println!("  + {heading}");
        }
        for heading in &plan.removed_headings {
            println!("  - {heading}");
        }
        if dry_run {
            continue;
        }
        if !yes && !confirm(&format!("Apply to {}? [y/N] ", repo.display()))? {
            println!("skipped");
            continue;
        }
        let outcome = apply_sync_doc(home, &plan)?;
        println!(
            "synced {} (undo: skillhub undo {})",
            repo.display(),
            outcome.id
        );
        applied += 1;
    }
    if dry_run {
        println!("dry run; nothing written");
    } else {
        println!("{applied} repo(s) synced");
    }
    Ok(())
}

fn confirm(prompt: &str) -> Result<bool, String> {
    if !io::stdin().is_terminal() {
        return Err("refusing to write without a TTY; pass --yes to apply".into());
    }
    print!("{prompt}");
    io::stdout().flush().map_err(|e| e.to_string())?;
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(|e| e.to_string())?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes" | "YES"))
}

fn now_iso() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{}", secs)
}

fn dirs_home() -> PathBuf {
    hub_core::settings::home_dir()
}
