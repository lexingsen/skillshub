use axum::{
    extract::{Multipart, Query, State},
    http::{header, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use hub_core::{
    api::collect_cached, config::default_paths, registry::Registry, remote, report,
    settings::Config, sources::SourceStore, store::CacheStats,
};
use std::{
    net::SocketAddr,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Instant,
};
use tokio::sync::RwLock;
use tower_http::services::{ServeDir, ServeFile};

#[derive(rust_embed::RustEmbed)]
#[folder = "../../web/dist"]
struct Assets;

/// Serve the SPA compiled into the binary, so `cargo install` ships a working UI.
async fn embedded_assets(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let asset = Assets::get(path).or_else(|| Assets::get("index.html"));
    match asset {
        Some(content) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            ([(header::CONTENT_TYPE, mime.as_ref())], content.data).into_response()
        }
        None => (
            StatusCode::NOT_FOUND,
            "web assets missing — run `cd web && npm run build` and rebuild",
        )
            .into_response(),
    }
}

struct Snapshot {
    value: serde_json::Value,
    scanned_at: Instant,
    duration_ms: u128,
    stats: CacheStats,
}

struct AppState {
    home: PathBuf,
    snapshot: RwLock<Option<Snapshot>>,
    scanning: AtomicBool,
}

const TARGET_IDS: [&str; 5] = ["agents", "claude", "cline", "windsurf", "cursor"];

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

fn fetch_options(home: &std::path::Path) -> remote::FetchOptions {
    let cfg = Config::load(home);
    remote::FetchOptions {
        timeout_secs: cfg.http_timeout_secs,
        proxy: cfg.http_proxy,
    }
}

/// Run a scan off the request path and replace the snapshot when it finishes.
async fn scan_now(state: Arc<AppState>) {
    if state.scanning.swap(true, Ordering::SeqCst) {
        return;
    }
    let started = Instant::now();
    let home = state.home.clone();

    let outcome = tokio::task::spawn_blocking(move || {
        let paths = default_paths(&home).apply_config(&Config::load(&home));
        let db = home.join(".skill-hub/cache.sqlite");
        let (topology, checks, docs, stats) = collect_cached(&paths, &db);
        let mut value = report::to_json(&topology, &checks, &docs);
        value["cache"] = serde_json::json!({ "hits": stats.hits, "misses": stats.misses });
        (value, stats)
    })
    .await;

    if let Ok((value, stats)) = outcome {
        *state.snapshot.write().await = Some(Snapshot {
            value,
            scanned_at: Instant::now(),
            duration_ms: started.elapsed().as_millis(),
            stats,
        });
    }
    state.scanning.store(false, Ordering::SeqCst);
}

async fn scan_meta(state: &Arc<AppState>) -> serde_json::Value {
    let scanning = state.scanning.load(Ordering::SeqCst);
    let guard = state.snapshot.read().await;
    match guard.as_ref() {
        Some(snap) => serde_json::json!({
            "scanning": scanning,
            "scanned_ago_secs": snap.scanned_at.elapsed().as_secs(),
            "duration_ms": snap.duration_ms,
            "cache_hits": snap.stats.hits,
            "cache_misses": snap.stats.misses,
        }),
        None => serde_json::json!({ "scanning": true, "scanned_ago_secs": null }),
    }
}

async fn map_handler(State(state): State<Arc<AppState>>) -> axum::Json<serde_json::Value> {
    let guard = state.snapshot.read().await;
    match guard.as_ref() {
        Some(snap) => {
            let mut value = snap.value.clone();
            value["scan"] = scan_meta(&state).await;
            axum::Json(value)
        }
        None => axum::Json(serde_json::json!({
            "scanning": true,
            "skills": [], "edges": [], "checks": [], "scan_errors": [], "project_docs": []
        })),
    }
}

async fn rescan_handler(State(state): State<Arc<AppState>>) -> axum::Json<serde_json::Value> {
    let started = !state.scanning.load(Ordering::SeqCst);
    if started {
        tokio::spawn(scan_now(state));
    }
    axum::Json(serde_json::json!({ "started": started }))
}

async fn status_handler(State(state): State<Arc<AppState>>) -> axum::Json<serde_json::Value> {
    axum::Json(scan_meta(&state).await)
}

#[derive(serde::Deserialize)]
struct SkillQuery {
    source: String,
    name: String,
}

async fn skill_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<SkillQuery>,
) -> axum::Json<serde_json::Value> {
    let guard = state.snapshot.read().await;
    let Some(snap) = guard.as_ref() else {
        return axum::Json(serde_json::json!({ "error": "scan in progress" }));
    };
    let payload = &snap.value;
    let Some(record) = hub_core::api::select_skill(payload, &q.source, &q.name) else {
        return axum::Json(serde_json::json!({ "error": "not found" }));
    };
    let path = record
        .get("path")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let content = std::fs::read(PathBuf::from(path).join("SKILL.md"))
        .map(|b| String::from_utf8_lossy(&b).to_string())
        .unwrap_or_default();
    let content: String = content.chars().take(200_000).collect();
    let edges: Vec<&serde_json::Value> = payload
        .get("edges")
        .and_then(|v| v.as_array())
        .map(|all| {
            all.iter()
                .filter(|e| e.get("skill").and_then(|v| v.as_str()) == Some(q.name.as_str()))
                .collect()
        })
        .unwrap_or_default();

    axum::Json(serde_json::json!({ "record": record, "content": content, "edges": edges }))
}

fn packages_payload(home: &std::path::Path) -> serde_json::Value {
    let registry = Registry::at(home);
    let packages: Vec<serde_json::Value> = registry
        .list()
        .into_iter()
        .map(|meta| {
            let installed: Vec<&str> = TARGET_IDS
                .iter()
                .copied()
                .filter(|id| {
                    target_dir(home, id)
                        .map(|dir| dir.join(&meta.name).is_dir())
                        .unwrap_or(false)
                })
                .collect();
            serde_json::json!({
                "name": meta.name,
                "description": meta.description,
                "latest": meta.latest,
                "versions": meta.versions,
                "installed": installed,
            })
        })
        .collect();
    serde_json::json!({ "packages": packages, "targets": TARGET_IDS })
}

#[derive(serde::Deserialize)]
struct PackageQuery {
    name: String,
    version: Option<String>,
}

async fn package_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<PackageQuery>,
) -> axum::Json<serde_json::Value> {
    let registry = Registry::at(&state.home);
    let Some(meta) = registry.get(&q.name) else {
        return axum::Json(serde_json::json!({ "error": "not found" }));
    };
    let version = q.version.unwrap_or_else(|| meta.latest.clone());
    let dir = registry.version_dir(&q.name, &version);
    let content = std::fs::read(dir.join("SKILL.md"))
        .map(|b| String::from_utf8_lossy(&b).to_string())
        .unwrap_or_default();
    let installed: Vec<&str> = TARGET_IDS
        .iter()
        .copied()
        .filter(|id| {
            target_dir(&state.home, id)
                .map(|d| d.join(&meta.name).is_dir())
                .unwrap_or(false)
        })
        .collect();
    axum::Json(serde_json::json!({
        "meta": meta,
        "version": version,
        "content": content,
        "installed": installed,
    }))
}

#[derive(serde::Deserialize)]
struct UninstallBody {
    name: String,
    targets: Vec<String>,
}

async fn uninstall_handler(
    State(state): State<Arc<AppState>>,
    axum::Json(body): axum::Json<UninstallBody>,
) -> axum::Json<serde_json::Value> {
    let mut removed = Vec::new();
    let mut errors = Vec::new();
    for id in body.targets {
        let Some(dir) = target_dir(&state.home, &id) else {
            errors.push(format!("unknown target: {id}"));
            continue;
        };
        let path = dir.join(&body.name);
        if !path.exists() {
            errors.push(format!("{id}: not installed"));
            continue;
        }
        match std::fs::remove_dir_all(&path) {
            Ok(_) => removed.push(id),
            Err(e) => errors.push(format!("{id}: {e}")),
        }
    }
    axum::Json(serde_json::json!({ "removed": removed, "errors": errors }))
}

#[derive(serde::Deserialize)]
struct RemoteQuery {
    source: String,
}

async fn remote_handler(
    State(state): State<Arc<AppState>>,
    Query(q): Query<RemoteQuery>,
) -> axum::Json<serde_json::Value> {
    let opts = fetch_options(&state.home);
    let result =
        tokio::task::spawn_blocking(move || remote::fetch_marketplace_with(&q.source, &opts)).await;
    match result {
        Ok(Ok(packages)) => axum::Json(serde_json::json!({ "ok": true, "packages": packages })),
        Ok(Err(e)) => axum::Json(serde_json::json!({ "ok": false, "error": e })),
        Err(e) => axum::Json(serde_json::json!({ "ok": false, "error": e.to_string() })),
    }
}

#[derive(serde::Deserialize)]
struct RemoteInstallBody {
    source: String,
    name: String,
    #[serde(default)]
    targets: Vec<String>,
}

async fn remote_install_handler(
    State(state): State<Arc<AppState>>,
    axum::Json(body): axum::Json<RemoteInstallBody>,
) -> axum::Json<serde_json::Value> {
    let home = state.home.clone();
    let targets = if body.targets.is_empty() {
        vec!["agents".to_string(), "claude".to_string()]
    } else {
        body.targets
    };
    let source = body.source.clone();
    let name = body.name.clone();
    let opts = fetch_options(&state.home);

    let result = tokio::task::spawn_blocking(move || {
        let packages = remote::fetch_marketplace_with(&source, &opts)?;
        let pkg = packages
            .into_iter()
            .find(|p| p.name == name)
            .ok_or_else(|| format!("{name} not in marketplace"))?;
        let registry = Registry::at(&home);
        let dirs: Vec<(String, PathBuf)> = targets
            .iter()
            .filter_map(|id| target_dir(&home, id).map(|d| (id.clone(), d)))
            .collect();
        remote::install_remote(&pkg, &registry, &dirs)
    })
    .await;

    match result {
        Ok(Ok(paths)) => axum::Json(serde_json::json!({
            "ok": true,
            "installed": paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>()
        })),
        Ok(Err(e)) => axum::Json(serde_json::json!({ "ok": false, "error": e })),
        Err(e) => axum::Json(serde_json::json!({ "ok": false, "error": e.to_string() })),
    }
}

async fn sources_handler(State(state): State<Arc<AppState>>) -> axum::Json<serde_json::Value> {
    let store = SourceStore::at(&state.home);
    let _ = store.seed_from_claude_settings(&state.home.join(".claude/settings.json"));
    axum::Json(serde_json::json!({ "sources": store.load() }))
}

#[derive(serde::Deserialize)]
struct AddSourceBody {
    url: String,
    name: Option<String>,
}

async fn source_add_handler(
    State(state): State<Arc<AppState>>,
    axum::Json(body): axum::Json<AddSourceBody>,
) -> axum::Json<serde_json::Value> {
    let store = SourceStore::at(&state.home);
    match store.add(&body.url, body.name.as_deref()) {
        Ok(entry) => axum::Json(serde_json::json!({ "ok": true, "source": entry })),
        Err(e) => axum::Json(serde_json::json!({ "ok": false, "error": e })),
    }
}

#[derive(serde::Deserialize)]
struct SourceIdBody {
    id: String,
}

async fn source_remove_handler(
    State(state): State<Arc<AppState>>,
    axum::Json(body): axum::Json<SourceIdBody>,
) -> axum::Json<serde_json::Value> {
    let store = SourceStore::at(&state.home);
    match store.remove(&body.id) {
        Ok(_) => axum::Json(serde_json::json!({ "ok": true })),
        Err(e) => axum::Json(serde_json::json!({ "ok": false, "error": e })),
    }
}

#[derive(serde::Deserialize)]
struct ToggleSourceBody {
    id: String,
    enabled: bool,
}

async fn source_toggle_handler(
    State(state): State<Arc<AppState>>,
    axum::Json(body): axum::Json<ToggleSourceBody>,
) -> axum::Json<serde_json::Value> {
    let store = SourceStore::at(&state.home);
    match store.toggle(&body.id, body.enabled) {
        Ok(_) => axum::Json(serde_json::json!({ "ok": true })),
        Err(e) => axum::Json(serde_json::json!({ "ok": false, "error": e })),
    }
}

async fn source_sync_handler(
    State(state): State<Arc<AppState>>,
    axum::Json(body): axum::Json<SourceIdBody>,
) -> axum::Json<serde_json::Value> {
    let store = SourceStore::at(&state.home);
    let Some(entry) = store.load().into_iter().find(|s| s.id == body.id) else {
        return axum::Json(serde_json::json!({ "ok": false, "error": "source not found" }));
    };
    let url = entry.url.clone();
    let opts = fetch_options(&state.home);
    let result =
        tokio::task::spawn_blocking(move || remote::fetch_marketplace_with(&url, &opts)).await;
    match result {
        Ok(Ok(packages)) => {
            let now = now_stamp();
            let _ = store.record_sync(&body.id, &now, packages.len());
            axum::Json(serde_json::json!({
                "ok": true,
                "count": packages.len(),
                "packages": packages,
                "last_sync": now,
            }))
        }
        Ok(Err(e)) => axum::Json(serde_json::json!({ "ok": false, "error": e })),
        Err(e) => axum::Json(serde_json::json!({ "ok": false, "error": e.to_string() })),
    }
}

fn now_stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{}", secs)
}

async fn packages_handler(State(state): State<Arc<AppState>>) -> axum::Json<serde_json::Value> {
    axum::Json(packages_payload(&state.home))
}

#[derive(serde::Deserialize)]
struct InstallBody {
    name: String,
    #[serde(default)]
    targets: Vec<String>,
    #[serde(default)]
    force: bool,
    version: Option<String>,
}

async fn install_handler(
    State(state): State<Arc<AppState>>,
    axum::Json(body): axum::Json<InstallBody>,
) -> axum::Json<serde_json::Value> {
    let registry = Registry::at(&state.home);
    let targets = if body.targets.is_empty() {
        vec!["agents".to_string(), "claude".to_string()]
    } else {
        body.targets
    };
    let mut installed = Vec::new();
    let mut errors = Vec::new();
    for id in targets {
        let Some(dir) = target_dir(&state.home, &id) else {
            errors.push(format!("unknown target: {id}"));
            continue;
        };
        match registry.install(&body.name, body.version.as_deref(), &dir, body.force) {
            Ok(dest) => installed.push(serde_json::json!({ "target": id, "path": dest })),
            Err(e) => errors.push(format!("{id}: {e}")),
        }
    }
    axum::Json(serde_json::json!({ "installed": installed, "errors": errors }))
}

#[derive(serde::Deserialize)]
struct PublishBody {
    path: String,
    name: Option<String>,
    version: Option<String>,
}

async fn publish_handler(
    State(state): State<Arc<AppState>>,
    axum::Json(body): axum::Json<PublishBody>,
) -> axum::Json<serde_json::Value> {
    let registry = Registry::at(&state.home);
    let version = body.version.unwrap_or_else(|| "0.1.0".to_string());
    match registry.publish_dir(
        PathBuf::from(&body.path).as_path(),
        body.name.as_deref(),
        &version,
        "now",
    ) {
        Ok(meta) => axum::Json(serde_json::json!({ "ok": true, "package": meta })),
        Err(e) => axum::Json(serde_json::json!({ "ok": false, "error": e })),
    }
}

#[derive(serde::Deserialize)]
struct UnpublishBody {
    name: String,
    version: Option<String>,
}

async fn unpublish_handler(
    State(state): State<Arc<AppState>>,
    axum::Json(body): axum::Json<UnpublishBody>,
) -> axum::Json<serde_json::Value> {
    let registry = Registry::at(&state.home);
    let result = match &body.version {
        Some(version) => registry.remove_version(&body.name, version),
        None => registry.remove_package(&body.name),
    };
    match result {
        Ok(()) => axum::Json(serde_json::json!({ "ok": true })),
        Err(e) => axum::Json(serde_json::json!({ "ok": false, "error": e })),
    }
}

/// Accept a .zip upload, extract it, and publish the folder that contains SKILL.md.
async fn upload_handler(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> axum::Json<serde_json::Value> {
    let tmp = std::env::temp_dir().join(format!("hubupload{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);

    let mut saved: Option<(Vec<u8>, String)> = None;
    while let Ok(Some(field)) = multipart.next_field().await {
        if field.name() == Some("file") {
            let filename = field.file_name().unwrap_or("upload.zip").to_string();
            match field.bytes().await {
                Ok(bytes) => saved = Some((bytes.to_vec(), filename)),
                Err(e) => {
                    return axum::Json(serde_json::json!({ "ok": false, "error": e.to_string() }))
                }
            }
        }
    }
    let Some((bytes, filename)) = saved else {
        return axum::Json(serde_json::json!({ "ok": false, "error": "no file field" }));
    };
    if bytes.len() > 20 * 1024 * 1024 {
        return axum::Json(serde_json::json!({ "ok": false, "error": "file larger than 20 MB" }));
    }
    if let Err(e) = std::fs::create_dir_all(&tmp) {
        return axum::Json(serde_json::json!({ "ok": false, "error": e.to_string() }));
    }

    if filename.to_lowercase().ends_with(".zip") {
        let reader = std::io::Cursor::new(bytes);
        let mut archive = match zip::ZipArchive::new(reader) {
            Ok(a) => a,
            Err(e) => {
                return axum::Json(
                    serde_json::json!({ "ok": false, "error": format!("bad zip: {e}") }),
                )
            }
        };
        for i in 0..archive.len() {
            let mut file = match archive.by_index(i) {
                Ok(f) => f,
                Err(_) => continue,
            };
            let Some(name) = file.enclosed_name() else {
                continue;
            };
            let out = tmp.join(name);
            if file.is_dir() {
                let _ = std::fs::create_dir_all(&out);
            } else if let Some(parent) = out.parent() {
                let _ = std::fs::create_dir_all(parent);
                let mut buf = Vec::new();
                use std::io::Read;
                if file.read_to_end(&mut buf).is_ok() {
                    let _ = std::fs::write(&out, buf);
                }
            }
        }
    } else {
        let dir = tmp.join("uploaded");
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("SKILL.md"), bytes);
    }

    let Some(root) = find_skill_root(&tmp) else {
        let _ = std::fs::remove_dir_all(&tmp);
        return axum::Json(
            serde_json::json!({ "ok": false, "error": "no SKILL.md in the package" }),
        );
    };
    let registry = Registry::at(&state.home);
    let result = registry.publish_dir(&root, None, "0.1.0", "now");
    let _ = std::fs::remove_dir_all(&tmp);
    match result {
        Ok(meta) => axum::Json(serde_json::json!({ "ok": true, "package": meta })),
        Err(e) => axum::Json(serde_json::json!({ "ok": false, "error": e })),
    }
}

fn find_skill_root(dir: &PathBuf) -> Option<PathBuf> {
    let mut best: Option<(usize, PathBuf)> = None;
    for entry in walkdir::WalkDir::new(dir)
        .max_depth(3)
        .into_iter()
        .filter_map(Result::ok)
    {
        if entry.file_name() == "SKILL.md" && entry.file_type().is_file() {
            let parent = entry.path().parent()?.to_path_buf();
            let depth = parent.components().count();
            if best.as_ref().map(|(d, _)| depth < *d).unwrap_or(true) {
                best = Some((depth, parent));
            }
        }
    }
    best.map(|(_, p)| p)
}

/// Port used when neither `--port` nor `config.toml` sets one.
pub const DEFAULT_PORT: u16 = 7070;

fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/map", get(map_handler))
        .route("/api/status", get(status_handler))
        .route("/api/rescan", post(rescan_handler))
        .route("/api/skill", get(skill_handler))
        .route("/api/packages", get(packages_handler))
        .route("/api/package", get(package_handler))
        .route("/api/uninstall", post(uninstall_handler))
        .route("/api/remote", get(remote_handler))
        .route("/api/remote/install", post(remote_install_handler))
        .route("/api/sources", get(sources_handler))
        .route("/api/sources/add", post(source_add_handler))
        .route("/api/sources/remove", post(source_remove_handler))
        .route("/api/sources/toggle", post(source_toggle_handler))
        .route("/api/sources/sync", post(source_sync_handler))
        .route("/api/install", post(install_handler))
        .route("/api/publish", post(publish_handler))
        .route("/api/unpublish", post(unpublish_handler))
        .route("/api/upload", post(upload_handler))
        .with_state(state)
}

async fn auto_sync(state: Arc<AppState>) {
    let minutes = Config::load(&state.home).sync_interval_minutes.unwrap_or(0);
    if minutes == 0 {
        return;
    }
    let period = std::time::Duration::from_secs(minutes.saturating_mul(60));
    loop {
        tokio::time::sleep(period).await;
        let home = state.home.clone();
        let _ = tokio::task::spawn_blocking(move || {
            let opts = fetch_options(&home);
            let store = SourceStore::at(&home);
            for entry in store.load().into_iter().filter(|s| s.enabled) {
                if let Ok(packages) = remote::fetch_marketplace_with(&entry.url, &opts) {
                    let _ = store.record_sync(&entry.id, &now_stamp(), packages.len());
                }
            }
        })
        .await;
    }
}

/// Start the console. Binds 127.0.0.1 only.
pub async fn serve(home: PathBuf, port: u16, web: Option<PathBuf>) -> std::io::Result<()> {
    let state = Arc::new(AppState {
        home,
        snapshot: RwLock::new(None),
        scanning: AtomicBool::new(false),
    });

    // Scan in the background from the start; /api/map answers "scanning" until it lands.
    tokio::spawn(scan_now(state.clone()));
    tokio::spawn(auto_sync(state.clone()));

    let app = build_router(state);

    // `--web <dir>` serves from disk (dev); otherwise serve the embedded build.
    let app = match web {
        Some(dir) => {
            let index = dir.join("index.html");
            app.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)))
        }
        None => app.fallback(embedded_assets),
    };

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("skillhub listening on http://{addr}");
    axum::serve(listener, app).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use http_body_util::BodyExt;
    use tower::util::ServiceExt;

    struct Home(PathBuf);

    impl Home {
        fn new(tag: &str) -> Self {
            let p = std::env::temp_dir().join(format!("hubapi{}_{}", tag, std::process::id()));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            // A machine with Claude Code installed but no plugins: keeps scans error-free.
            std::fs::create_dir_all(p.join(".claude/plugins/cache")).unwrap();
            std::fs::write(
                p.join(".claude/plugins/installed_plugins.json"),
                r#"{"plugins":{}}"#,
            )
            .unwrap();
            Home(p)
        }

        fn skill(&self, rel: &str, name: &str, desc: &str, body: &str) -> PathBuf {
            let dir = self.0.join(rel).join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(
                dir.join("SKILL.md"),
                format!("---\nname: {name}\ndescription: {desc}\n---\n{body}\n"),
            )
            .unwrap();
            dir
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    async fn app(home: &Home) -> Router {
        let state = Arc::new(AppState {
            home: home.0.clone(),
            snapshot: RwLock::new(None),
            scanning: AtomicBool::new(false),
        });
        scan_now(state.clone()).await;
        build_router(state)
    }

    async fn call(
        app: &Router,
        method: &str,
        uri: &str,
        body: Option<serde_json::Value>,
    ) -> (StatusCode, serde_json::Value) {
        let builder = Request::builder().method(method).uri(uri);
        let request = match body {
            Some(value) => builder
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(value.to_string()))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        let response = app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
        (status, value)
    }

    fn skill_home(tag: &str) -> Home {
        let home = Home::new(tag);
        home.skill(".claude/skills", "alpha", "does alpha", "alpha body");
        home.skill(".agents/skills", "beta", "does beta", "beta body");
        home
    }

    #[tokio::test]
    async fn map_lists_scanned_skills() {
        let home = skill_home("map");
        let app = app(&home).await;
        let (status, body) = call(&app, "GET", "/api/map", None).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["skills"].as_array().unwrap().len(), 2);
        assert_eq!(body["scan"]["scanning"], false);
        assert_eq!(body["checks"].as_array().unwrap().len(), 7);
        assert!(body["scan_errors"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn status_reports_a_finished_scan() {
        let home = skill_home("status");
        let app = app(&home).await;
        let (status, body) = call(&app, "GET", "/api/status", None).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["scanning"], false);
        assert!(body["scanned_ago_secs"].is_number());
        assert!(body["cache_misses"].as_u64().unwrap() >= 1);
    }

    #[tokio::test]
    async fn skill_detail_returns_content() {
        let home = skill_home("detail");
        let app = app(&home).await;
        let (status, body) = call(
            &app,
            "GET",
            "/api/skill?source=claude-personal&name=alpha",
            None,
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["record"]["name"], "alpha");
        assert!(body["content"].as_str().unwrap().contains("alpha body"));
    }

    #[tokio::test]
    async fn unknown_skill_returns_an_error() {
        let home = skill_home("ghost");
        let app = app(&home).await;
        let (_, body) = call(
            &app,
            "GET",
            "/api/skill?source=claude-personal&name=ghost",
            None,
        )
        .await;

        assert_eq!(body["error"], "not found");
    }

    #[tokio::test]
    async fn publish_install_uninstall_roundtrip() {
        let home = Home::new("roundtrip");
        let source = home.skill("work", "pkg", "a package", "pkg body");
        let app = app(&home).await;

        let (_, published) = call(
            &app,
            "POST",
            "/api/publish",
            Some(serde_json::json!({ "path": source, "version": "0.2.0" })),
        )
        .await;
        assert_eq!(published["ok"], true);
        assert_eq!(published["package"]["name"], "pkg");
        assert_eq!(published["package"]["latest"], "0.2.0");

        let (_, packages) = call(&app, "GET", "/api/packages", None).await;
        assert_eq!(packages["packages"].as_array().unwrap().len(), 1);

        let (_, installed) = call(
            &app,
            "POST",
            "/api/install",
            Some(serde_json::json!({ "name": "pkg", "targets": ["agents"] })),
        )
        .await;
        assert!(installed["errors"].as_array().unwrap().is_empty());
        assert_eq!(installed["installed"].as_array().unwrap().len(), 1);
        assert!(home.0.join(".agents/skills/pkg/SKILL.md").is_file());

        let (_, detail) = call(&app, "GET", "/api/package?name=pkg", None).await;
        assert_eq!(detail["installed"][0], "agents");
        assert!(detail["content"].as_str().unwrap().contains("pkg body"));

        let (_, removed) = call(
            &app,
            "POST",
            "/api/uninstall",
            Some(serde_json::json!({ "name": "pkg", "targets": ["agents"] })),
        )
        .await;
        assert_eq!(removed["removed"][0], "agents");
        assert!(!home.0.join(".agents/skills/pkg").exists());
    }

    #[tokio::test]
    async fn unpublish_removes_a_version_then_the_package() {
        let home = Home::new("unpublish");
        let source = home.skill("work", "pkg", "a package", "body");
        let app = app(&home).await;
        call(
            &app,
            "POST",
            "/api/publish",
            Some(serde_json::json!({ "path": source, "version": "0.1.0" })),
        )
        .await;
        call(
            &app,
            "POST",
            "/api/publish",
            Some(serde_json::json!({ "path": source, "version": "0.2.0" })),
        )
        .await;

        let (_, removed) = call(
            &app,
            "POST",
            "/api/unpublish",
            Some(serde_json::json!({ "name": "pkg", "version": "0.2.0" })),
        )
        .await;
        assert_eq!(removed["ok"], true);
        let (_, detail) = call(&app, "GET", "/api/package?name=pkg", None).await;
        assert_eq!(detail["meta"]["latest"], "0.1.0");

        call(
            &app,
            "POST",
            "/api/unpublish",
            Some(serde_json::json!({ "name": "pkg" })),
        )
        .await;
        let (_, packages) = call(&app, "GET", "/api/packages", None).await;
        assert!(packages["packages"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn sources_can_be_added_toggled_and_removed() {
        let home = Home::new("sources");
        let app = app(&home).await;

        let (_, added) = call(
            &app,
            "POST",
            "/api/sources/add",
            Some(serde_json::json!({ "url": "acme/skills" })),
        )
        .await;
        assert_eq!(added["ok"], true);
        let id = added["source"]["id"].as_str().unwrap().to_string();
        assert!(added["source"]["url"]
            .as_str()
            .unwrap()
            .starts_with("https://raw.githubusercontent.com/acme/skills/"));

        let (_, list) = call(&app, "GET", "/api/sources", None).await;
        assert_eq!(list["sources"].as_array().unwrap().len(), 1);

        call(
            &app,
            "POST",
            "/api/sources/toggle",
            Some(serde_json::json!({ "id": id, "enabled": false })),
        )
        .await;
        let (_, list) = call(&app, "GET", "/api/sources", None).await;
        assert_eq!(list["sources"][0]["enabled"], false);

        call(
            &app,
            "POST",
            "/api/sources/remove",
            Some(serde_json::json!({ "id": id })),
        )
        .await;
        let (_, list) = call(&app, "GET", "/api/sources", None).await;
        assert!(list["sources"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn rescan_endpoint_starts_a_scan() {
        let home = skill_home("rescan");
        let app = app(&home).await;
        let (_, body) = call(&app, "POST", "/api/rescan", None).await;
        assert_eq!(body["started"], true);
    }

    #[tokio::test]
    async fn upload_publishes_a_skill_md() {
        let home = Home::new("upload");
        let app = app(&home).await;
        let boundary = "hub-test-boundary";
        let content = "---\nname: uploaded\ndescription: from upload\n---\nbody\n";
        let body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"SKILL.md\"\r\nContent-Type: text/markdown\r\n\r\n{content}\r\n--{boundary}--\r\n"
        );
        let request = Request::builder()
            .method("POST")
            .uri("/api/upload")
            .header(
                header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(Body::from(body))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();

        assert_eq!(value["ok"], true);
        assert_eq!(value["package"]["name"], "uploaded");
    }
}
