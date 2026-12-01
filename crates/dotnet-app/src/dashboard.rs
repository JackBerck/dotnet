//! Embedded Lightweight HTTP Dashboard Server for Dotnet Desktop UI.

use crate::jobs::JobRegistry;
use crate::service_manager::AppServiceManager;
use crate::ui::DASHBOARD_HTML;
use anyhow::{anyhow, Context, Result};
use dotnet_core::catalog::{CatalogLoader, RemoteCatalog};
use dotnet_core::discovery::{compare_versions, DiscoverySync, SyncReport, ToolSpec, TOOL_SPECS};
use dotnet_core::environment::EnvScope;
use dotnet_core::installation::store::InstalledToolStore;
use dotnet_core::installation::{ToolActivator, ToolInstaller};
use dotnet_core::models::ProjectInfo;
use dotnet_core::persistence::AppPaths;
use dotnet_core::services::framework_detector::FrameworkDetector;
use dotnet_core::services::hosts_manager::HostsFileManager;
use dotnet_core::services::nginx_manager::NginxManager;
use dotnet_core::services::path_shadow_analyzer::PathShadowAnalyzer;
use dotnet_core::services::php_config_manager::PhpConfigManager;
use dotnet_core::services::profile_store::ProfileStore;
use dotnet_core::services::project_manager::ProjectManager;
use dotnet_windows::get_active_tcp_listeners;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;
use tracing::{error, info, warn};

/// Shared state across dashboard API handlers.
#[derive(Clone)]
pub struct DashboardState {
    pub service_manager: Arc<AppServiceManager>,
    pub project_manager: Arc<Mutex<ProjectManager>>,
    pub profile_store: Arc<Mutex<ProfileStore>>,
    pub tool_store: Arc<Mutex<InstalledToolStore>>,
    pub php_config_manager: Arc<Mutex<PhpConfigManager>>,
    pub logs: Arc<Mutex<Vec<String>>>,
    pub jobs: JobRegistry,
    pub port: u16,
    pub event_loop_proxy: Option<tao::event_loop::EventLoopProxy<dotnet_windows::tray::TrayEvent>>,
}

impl DashboardState {
    pub async fn add_log(&self, msg: impl Into<String>) {
        let mut logs = self.logs.lock().await;
        let line = format!("[{}] {}", chrono_lite_timestamp(), msg.into());
        logs.push(line);
        if logs.len() > 500 {
            logs.remove(0);
        }
    }
}

fn chrono_lite_timestamp() -> String {
    let now = std::time::SystemTime::now();
    let duration = now
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = duration.as_secs();
    let hours = (secs / 3600) % 24;
    let mins = (secs / 60) % 60;
    let s = secs % 60;
    format!("{:02}:{:02}:{:02}", hours, mins, s)
}

/// Lightweight HTTP request struct.
#[derive(Debug, Default)]
pub struct HttpRequest {
    pub method: String,
    pub path: String,
    pub query: HashMap<String, String>,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

/// HTTP response struct.
pub struct HttpResponse {
    pub status_code: u16,
    pub status_text: &'static str,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn ok_html(html: &str) -> Self {
        Self {
            status_code: 200,
            status_text: "OK",
            content_type: "text/html; charset=utf-8",
            body: html.as_bytes().to_vec(),
        }
    }

    pub fn ok_json<T: Serialize>(data: &T) -> Self {
        match serde_json::to_vec(data) {
            Ok(body) => Self {
                status_code: 200,
                status_text: "OK",
                content_type: "application/json",
                body,
            },
            Err(e) => Self::error(500, &format!("JSON serialize error: {e}")),
        }
    }

    pub fn ok_msg(msg: &str) -> Self {
        let json = serde_json::json!({ "status": "ok", "message": msg });
        Self::ok_json(&json)
    }

    pub fn error(code: u16, msg: &str) -> Self {
        let json = serde_json::json!({ "status": "error", "message": msg });
        let body = serde_json::to_vec(&json).unwrap_or_else(|_| b"{}".to_vec());
        Self {
            status_code: code,
            status_text: match code {
                400 => "Bad Request",
                404 => "Not Found",
                _ => "Internal Server Error",
            },
            content_type: "application/json",
            body,
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let header = format!(
            "HTTP/1.1 {} {}\r\n\
             Content-Type: {}\r\n\
             Content-Length: {}\r\n\
             Access-Control-Allow-Origin: *\r\n\
             Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
             Access-Control-Allow-Headers: Content-Type\r\n\
             Connection: close\r\n\r\n",
            self.status_code,
            self.status_text,
            self.content_type,
            self.body.len()
        );
        let mut res = header.into_bytes();
        res.extend_from_slice(&self.body);
        res
    }
}

#[derive(Serialize)]
pub struct ToolDashboardItem {
    pub id: String,
    pub display_name: String,
    pub category: String,
    pub latest_version: String,
    pub is_installed: bool,
    pub installed_version: String,
}

#[derive(Deserialize)]
pub struct AddProjectPayload {
    pub path: String,
}

#[derive(Deserialize)]
pub struct HostEntryPayload {
    pub ip: Option<String>,
    pub hostname: Option<String>,
}

#[derive(Deserialize)]
pub struct RawTextPayload {
    pub content: String,
}

#[derive(Deserialize)]
pub struct PhpConfigUpdatePayload {
    pub settings: Option<HashMap<String, String>>,
    pub key: Option<String>,
    pub value: Option<String>,
}

#[derive(Deserialize)]
pub struct ToolPathPayload {
    pub id: String,
    pub path: String,
}

#[derive(Serialize)]
pub struct ToolInstallView {
    pub version: String,
    pub path: String,
    pub source: String,
    pub is_active: bool,
    pub is_managed: bool,
}

#[derive(Serialize)]
pub struct ToolOverview {
    pub id: String,
    pub display_name: String,
    pub category: String,
    pub homepage: Option<String>,
    /// A download catalog exists, so other versions can be installed.
    pub installable: bool,
    pub active_version: Option<String>,
    pub active_path: Option<String>,
    /// PATH dir that wins over the active version in regular (non-Dotnet) terminals.
    pub shadowed_by: Option<String>,
    pub installs: Vec<ToolInstallView>,
}

/// Run discovery + junction/env refresh (blocking).
pub fn run_sync(store: &InstalledToolStore) -> dotnet_core::Result<SyncReport> {
    let report = DiscoverySync::sync(store)?;
    let _ = ToolActivator::ensure_junctions(store);
    let _ = EnvScope::write_scripts(store);
    Ok(report)
}

/// Merge discovery specs, catalog manifests and installed records into one list (blocking).
pub fn tools_overview(store: &InstalledToolStore) -> Vec<ToolOverview> {
    let records = store.load_all().unwrap_or_default();
    let manifests = CatalogLoader::load_embedded().unwrap_or_default();

    let mut ids: Vec<String> = TOOL_SPECS.iter().map(|s| s.id.to_string()).collect();
    for m in &manifests {
        if !ids.iter().any(|i| i.eq_ignore_ascii_case(&m.id)) {
            ids.push(m.id.clone());
        }
    }

    let mut out: Vec<ToolOverview> = ids
        .into_iter()
        .map(|id| {
            let spec = ToolSpec::find(&id);
            let manifest = manifests.iter().find(|m| m.id.eq_ignore_ascii_case(&id));
            let mut installs: Vec<ToolInstallView> = records
                .iter()
                .filter(|r| r.tool_id.eq_ignore_ascii_case(&id))
                .map(|r| ToolInstallView {
                    version: r.version.clone(),
                    path: r.install_path.clone(),
                    source: r.source.clone(),
                    is_active: r.is_active,
                    is_managed: !r.is_adopted,
                })
                .collect();
            installs.sort_by(|a, b| compare_versions(&b.version, &a.version));
            let active = records
                .iter()
                .find(|r| r.tool_id.eq_ignore_ascii_case(&id) && r.is_active);
            ToolOverview {
                display_name: spec
                    .map(|s| s.display_name.to_string())
                    .or_else(|| manifest.map(|m| m.display_name.clone()))
                    .unwrap_or_else(|| id.clone()),
                category: spec
                    .map(|s| s.category.to_string())
                    .or_else(|| manifest.map(|m| m.category.clone()))
                    .unwrap_or_else(|| "other".into()),
                homepage: manifest.and_then(|m| m.homepage.clone()),
                installable: manifest.is_some(),
                active_version: active.map(|a| a.version.clone()),
                active_path: active.map(|a| a.install_path.clone()),
                shadowed_by: active.and_then(|a| ToolActivator::shadow_check(&id, &a.bin_dir())),
                installs,
                id,
            }
        })
        .collect();

    // Installed first, then installable, then the rest; alphabetical inside each group.
    out.sort_by(|a, b| {
        let rank = |t: &ToolOverview| (t.installs.is_empty(), !t.installable);
        rank(a)
            .cmp(&rank(b))
            .then_with(|| a.display_name.cmp(&b.display_name))
    });
    out
}

/// Decode `%XX` escapes and `+` in a query component.
pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => {
                        out.push(b);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Background HTTP Dashboard Server.
pub struct DashboardServer {
    state: DashboardState,
}

impl DashboardServer {
    pub fn new(state: DashboardState) -> Self {
        Self { state }
    }

    /// Run the server loop indefinitely.
    pub async fn run(self) -> Result<()> {
        let addr = SocketAddr::from(([127, 0, 0, 1], self.state.port));
        let listener = TcpListener::bind(addr)
            .await
            .with_context(|| format!("Failed to bind dashboard server to {addr}"))?;

        info!(
            "Embedded HTTP dashboard running on http://127.0.0.1:{}",
            self.state.port
        );
        self.state
            .add_log(format!(
                "Embedded HTTP dashboard running on http://127.0.0.1:{}",
                self.state.port
            ))
            .await;

        loop {
            match listener.accept().await {
                Ok((stream, _)) => {
                    let state = self.state.clone();
                    tokio::spawn(async move {
                        if let Err(e) = handle_connection(stream, state).await {
                            warn!("Dashboard connection error: {e}");
                        }
                    });
                }
                Err(e) => {
                    error!("Dashboard accept error: {e}");
                }
            }
        }
    }
}

const MAX_REQUEST_BYTES: usize = 16 * 1024 * 1024;

/// Read headers + the full `Content-Length` body (requests can exceed one TCP read).
async fn read_full_request(stream: &mut TcpStream) -> Result<Vec<u8>> {
    let mut data = Vec::with_capacity(8192);
    let mut chunk = [0u8; 16384];
    loop {
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&chunk[..n]);
        if data.len() > MAX_REQUEST_BYTES {
            return Err(anyhow!("Request too large"));
        }
        if let Some(header_end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&data[..header_end]).to_lowercase();
            let content_length = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .and_then(|v| v.trim().parse::<usize>().ok())
                .unwrap_or(0);
            if data.len() >= header_end + 4 + content_length {
                break;
            }
        }
    }
    Ok(data)
}

async fn handle_connection(mut stream: TcpStream, state: DashboardState) -> Result<()> {
    let data = read_full_request(&mut stream).await?;
    if data.is_empty() {
        return Ok(());
    }

    let request = parse_http_request(&data)?;

    // Handle CORS preflight
    let response = if request.method == "OPTIONS" {
        HttpResponse {
            status_code: 204,
            status_text: "No Content",
            content_type: "text/plain",
            body: Vec::new(),
        }
    } else {
        route_request(&request, &state).await
    };

    stream.write_all(&response.to_bytes()).await?;
    stream.flush().await?;
    Ok(())
}

fn parse_http_request(bytes: &[u8]) -> Result<HttpRequest> {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.lines();

    let request_line = lines.next().ok_or_else(|| anyhow!("Empty request"))?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_string();
    let full_path = parts.next().unwrap_or("/").to_string();

    let (path, query) = parse_path_and_query(&full_path);

    let mut headers = HashMap::new();
    let mut content_length = 0usize;

    for line in lines.by_ref() {
        if line.is_empty() || line == "\r" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_lowercase();
            let val = v.trim().to_string();
            if key == "content-length" {
                content_length = val.parse().unwrap_or(0);
            }
            headers.insert(key, val);
        }
    }

    let body = if content_length > 0 {
        if let Some(pos) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            let start = pos + 4;
            bytes
                .get(start..start + content_length)
                .unwrap_or_default()
                .to_vec()
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    Ok(HttpRequest {
        method,
        path,
        query,
        headers,
        body,
    })
}

fn parse_path_and_query(full_path: &str) -> (String, HashMap<String, String>) {
    let mut query_map = HashMap::new();
    if let Some((p, q)) = full_path.split_once('?') {
        for pair in q.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                query_map.insert(percent_decode(k), percent_decode(v));
            } else if !pair.is_empty() {
                query_map.insert(percent_decode(pair), String::new());
            }
        }
        (p.to_string(), query_map)
    } else {
        (full_path.to_string(), query_map)
    }
}

const APP_ICO: &[u8] = include_bytes!("../../../assets/app.ico");
const DOTNET_PNG: &[u8] = include_bytes!("../../../assets/dotnet.png");

async fn route_request(req: &HttpRequest, state: &DashboardState) -> HttpResponse {
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") | ("GET", "/index.html") => HttpResponse::ok_html(DASHBOARD_HTML),

        ("GET", "/favicon.ico") => HttpResponse {
            status_code: 200,
            status_text: "OK",
            content_type: "image/x-icon",
            body: APP_ICO.to_vec(),
        },

        ("GET", "/api/app/icon.png") | ("GET", "/assets/dotnet.png") => HttpResponse {
            status_code: 200,
            status_text: "OK",
            content_type: "image/png",
            body: DOTNET_PNG.to_vec(),
        },

        ("GET", "/api/status") => {
            let p_store = state.profile_store.lock().await;
            let active_profile = p_store
                .get_active_profile()
                .map(|p| p.name)
                .unwrap_or_else(|_| "Local".to_string());

            let statuses = state.service_manager.get_all_statuses().await;
            let running = statuses.iter().filter(|s| s.is_running).count();

            let res = serde_json::json!({
                "status": "online",
                "profile": active_profile,
                "services_running": running,
                "services_total": statuses.len(),
                "version": env!("CARGO_PKG_VERSION"),
                "data_dir": AppPaths::data_dir().to_string_lossy(),
                "elevated": dotnet_windows::is_elevated(),
            });
            HttpResponse::ok_json(&res)
        }

        ("GET", "/api/services") => {
            let statuses = state.service_manager.get_all_statuses().await;
            HttpResponse::ok_json(&statuses)
        }

        ("POST", "/api/services/action") => {
            let id = req.query.get("id").map(|s| s.as_str()).unwrap_or("");
            let action = req.query.get("action").map(|s| s.as_str()).unwrap_or("");

            match action {
                "start" => match state.service_manager.start_service(id).await {
                    Ok(_) => {
                        state
                            .add_log(format!("[ACTION] Service '{id}' start succeeded."))
                            .await;
                        HttpResponse::ok_msg(&format!("Service '{id}' started"))
                    }
                    Err(e) => {
                        state
                            .add_log(format!("[ACTION] Failed to start service '{id}': {e}"))
                            .await;
                        HttpResponse::error(500, &format!("Failed to start '{id}': {e}"))
                    }
                },
                "stop" => match state.service_manager.stop_service(id).await {
                    Ok(_) => {
                        state
                            .add_log(format!("[ACTION] Service '{id}' stop succeeded."))
                            .await;
                        HttpResponse::ok_msg(&format!("Service '{id}' stopped"))
                    }
                    Err(e) => {
                        state
                            .add_log(format!("[ACTION] Failed to stop service '{id}': {e}"))
                            .await;
                        HttpResponse::error(500, &format!("Failed to stop '{id}': {e}"))
                    }
                },
                "restart" => match state.service_manager.restart_service(id).await {
                    Ok(_) => {
                        state
                            .add_log(format!("[ACTION] Service '{id}' restart succeeded."))
                            .await;
                        HttpResponse::ok_msg(&format!("Service '{id}' restarted"))
                    }
                    Err(e) => {
                        state
                            .add_log(format!("[ACTION] Failed to restart service '{id}': {e}"))
                            .await;
                        HttpResponse::error(500, &format!("Failed to restart '{id}': {e}"))
                    }
                },
                _ => HttpResponse::error(400, "Invalid service action"),
            }
        }

        ("POST", "/api/services/start-all") => match state.service_manager.start_all().await {
            Ok(_) => {
                state
                    .add_log("[BATCH] All services started successfully.")
                    .await;
                HttpResponse::ok_msg("All services started successfully")
            }
            Err(e) => {
                state
                    .add_log(format!("[BATCH] Failed to start all services: {e}"))
                    .await;
                HttpResponse::error(500, &format!("Error starting all services: {e}"))
            }
        },

        ("POST", "/api/services/stop-all") => match state.service_manager.stop_all().await {
            Ok(_) => {
                state.add_log("[BATCH] All services stopped.").await;
                HttpResponse::ok_msg("All services stopped successfully")
            }
            Err(e) => {
                state
                    .add_log(format!("[BATCH] Failed to stop all services: {e}"))
                    .await;
                HttpResponse::error(500, &format!("Error stopping all services: {e}"))
            }
        },

        ("POST", "/api/nginx/reload") => {
            let nginx_dir = AppPaths::tools_dir().join("nginx").join("current");
            match NginxManager::reload_nginx(&nginx_dir).await {
                Ok((true, output)) => {
                    state.add_log(format!("Nginx reloaded: {output}")).await;
                    HttpResponse::ok_msg(&format!("Nginx reloaded: {output}"))
                }
                Ok((false, err)) => {
                    HttpResponse::error(500, &format!("Nginx reload failed: {err}"))
                }
                Err(e) => HttpResponse::error(500, &format!("Nginx reload error: {e}")),
            }
        }

        ("POST", "/api/profile/switch") => {
            let id = req
                .query
                .get("id")
                .map(|s| s.as_str())
                .unwrap_or("standalone");
            let p_store = state.profile_store.lock().await;

            match p_store.set_active_profile(id) {
                Ok(_) => {
                    state
                        .add_log(format!("Switched active profile to '{id}'."))
                        .await;
                    HttpResponse::ok_msg(&format!("Profile switched to '{id}'"))
                }
                Err(e) => HttpResponse::error(500, &format!("Failed to switch profile: {e}")),
            }
        }

        ("GET", "/api/projects") => {
            let pm = state.project_manager.lock().await;
            match pm.get_projects() {
                Ok(projects) => HttpResponse::ok_json(&projects),
                Err(e) => HttpResponse::error(500, &format!("Error reading projects: {e}")),
            }
        }

        ("POST", "/api/projects/add") => {
            match serde_json::from_slice::<AddProjectPayload>(&req.body) {
                Ok(payload) => {
                    let path = Path::new(&payload.path);
                    if !path.is_dir() {
                        return HttpResponse::error(400, "Provided path is not a valid directory");
                    }

                    let detected = FrameworkDetector::detect(path);

                    let project = ProjectInfo {
                        id: uuid::Uuid::new_v4().to_string(),
                        name: detected.suggested_name,
                        path: path.to_string_lossy().to_string(),
                        framework: detected.framework,
                        dev_command: if detected.dev_command.is_empty() {
                            None
                        } else {
                            Some(detected.dev_command)
                        },
                        public_directory: detected.public_directory,
                        nginx_host: Some(detected.suggested_host),
                        ssl_enabled: true,
                        dev_port: detected.suggested_port,
                        php_version: Some("8.3".to_string()),
                        node_version: None,
                        database_type: Some("MySQL".to_string()),
                        database_name: None,
                        requires_redis: false,
                        nginx_site_mode: Some("auto".to_string()),
                        notes: None,
                    };

                    let pm = state.project_manager.lock().await;
                    match pm.add_or_update_project(project.clone()) {
                        Ok(_) => {
                            state
                                .add_log(format!(
                                    "Project '{}' registered at '{}'.",
                                    project.name, project.path
                                ))
                                .await;
                            HttpResponse::ok_json(&project)
                        }
                        Err(e) => {
                            HttpResponse::error(500, &format!("Failed to persist project: {e}"))
                        }
                    }
                }
                Err(e) => HttpResponse::error(400, &format!("Invalid JSON payload: {e}")),
            }
        }

        ("POST", "/api/projects/delete") => {
            let id = req.query.get("id").map(|s| s.as_str()).unwrap_or("");
            let pm = state.project_manager.lock().await;
            match pm.delete_project(id) {
                Ok(deleted) => {
                    if deleted {
                        state.add_log(format!("Project '{id}' deleted.")).await;
                        HttpResponse::ok_msg("Project deleted")
                    } else {
                        HttpResponse::error(404, "Project not found")
                    }
                }
                Err(e) => HttpResponse::error(500, &format!("Error deleting project: {e}")),
            }
        }

        ("POST", "/api/projects/launch") => {
            let id = req.query.get("id").map(|s| s.as_str()).unwrap_or("");
            let action = req.query.get("action").map(|s| s.as_str()).unwrap_or("");
            let pm = state.project_manager.lock().await;

            let proj = match pm.get_project_by_id(id) {
                Ok(Some(p)) => p,
                Ok(None) => return HttpResponse::error(404, "Project not found"),
                Err(e) => return HttpResponse::error(500, &format!("Project lookup error: {e}")),
            };

            let proj_path = PathBuf::from(&proj.path);
            let result = match action {
                "run" => ProjectManager::launch_dev_command(&proj),
                "explorer" => ProjectManager::open_in_explorer(&proj_path),
                "terminal" => ProjectManager::open_terminal(&proj_path),
                "code" => ProjectManager::open_in_vscode(&proj_path),
                _ => Err(dotnet_core::CoreError::Config(format!(
                    "Unknown launch action '{action}'"
                ))),
            };

            match result {
                Ok(_) => {
                    state
                        .add_log(format!("Launched '{action}' for project '{}'.", proj.name))
                        .await;
                    HttpResponse::ok_msg(&format!("Launched '{action}'"))
                }
                Err(e) => HttpResponse::error(500, &format!("Failed to launch '{action}': {e}")),
            }
        }

        ("GET", "/api/tools") => {
            let store = state.tool_store.lock().await.clone();
            match tokio::task::spawn_blocking(move || tools_overview(&store)).await {
                Ok(items) => HttpResponse::ok_json(&items),
                Err(e) => HttpResponse::error(500, &format!("Tool overview failed: {e}")),
            }
        }

        ("GET", "/api/tools/versions") => {
            let id = req.query.get("id").cloned().unwrap_or_default();
            let refresh = req.query.get("refresh").map(|v| v == "1").unwrap_or(false);
            let manifest = match CatalogLoader::find_embedded(&id) {
                Ok(Some(m)) => m,
                Ok(None) => return HttpResponse::error(404, "This tool has no download catalog"),
                Err(e) => return HttpResponse::error(500, &format!("Catalog error: {e}")),
            };
            let list = RemoteCatalog::list(&manifest, refresh).await;
            HttpResponse::ok_json(&list)
        }

        ("POST", "/api/tools/scan") | ("POST", "/api/tools/sync") => {
            let store = state.tool_store.lock().await.clone();
            match tokio::task::spawn_blocking(move || run_sync(&store)).await {
                Ok(Ok(report)) => {
                    state
                        .add_log(format!("[SYNC] Tool discovery: {}", report.summary()))
                        .await;
                    HttpResponse::ok_json(&report)
                }
                Ok(Err(e)) => HttpResponse::error(500, &format!("Sync error: {e}")),
                Err(e) => HttpResponse::error(500, &format!("Sync task failed: {e}")),
            }
        }

        ("POST", "/api/tools/install") => {
            let id = req.query.get("id").cloned().unwrap_or_default();
            let version = req.query.get("version").cloned().unwrap_or_default();
            let activate = req.query.get("activate").map(|v| v == "1").unwrap_or(false);

            let manifest = match CatalogLoader::find_embedded(&id) {
                Ok(Some(m)) => m,
                Ok(None) => return HttpResponse::error(404, "Tool not found in catalog"),
                Err(e) => return HttpResponse::error(500, &format!("Catalog error: {e}")),
            };
            let tool_version = if version.is_empty() {
                RemoteCatalog::list(&manifest, false)
                    .await
                    .versions
                    .into_iter()
                    .next()
            } else {
                RemoteCatalog::find_version(&manifest, &version).await
            };
            let Some(tool_version) = tool_version else {
                return HttpResponse::error(404, "Requested version not found");
            };
            if let Some(job) = state.jobs.running_for(&manifest.id, &tool_version.version) {
                return HttpResponse::ok_json(&job);
            }

            let job = state.jobs.start(
                &manifest.id,
                &tool_version.version,
                &format!("{} {}", manifest.display_name, tool_version.version),
            );
            state
                .add_log(format!(
                    "[TOOLS] Downloading {} {}...",
                    manifest.display_name, tool_version.version
                ))
                .await;

            let store = state.tool_store.lock().await.clone();
            let jobs = state.jobs.clone();
            let task_state = state.clone();
            let job_id = job.id.clone();
            tokio::spawn(async move {
                let progress_jobs = jobs.clone();
                let progress_id = job_id.clone();
                let result =
                    ToolInstaller::install(&manifest, &tool_version, &store, activate, move |p| {
                        progress_jobs.progress(&progress_id, p)
                    })
                    .await;
                match result {
                    Ok(path) => {
                        let msg = format!(
                            "{} {} installed to {}",
                            manifest.display_name,
                            tool_version.version,
                            path.display()
                        );
                        task_state.add_log(format!("[TOOLS] {msg}")).await;
                        jobs.finish(&job_id, Ok(msg));
                    }
                    Err(e) => {
                        let msg = format!(
                            "{} {} failed: {e}",
                            manifest.display_name, tool_version.version
                        );
                        task_state.add_log(format!("[TOOLS] {msg}")).await;
                        jobs.finish(&job_id, Err(msg));
                    }
                }
            });
            HttpResponse::ok_json(&job)
        }

        ("POST", "/api/tools/use") => {
            let payload: ToolPathPayload = match serde_json::from_slice(&req.body) {
                Ok(p) => p,
                Err(e) => return HttpResponse::error(400, &format!("Invalid JSON payload: {e}")),
            };
            let store = state.tool_store.lock().await.clone();
            let (id, path) = (payload.id.clone(), payload.path.clone());
            let result = tokio::task::spawn_blocking(move || {
                ToolActivator::activate(&store, &id, &path, true)
            })
            .await;
            match result {
                Ok(Ok(outcome)) => {
                    if outcome.tool_id.eq_ignore_ascii_case("php") {
                        // PHP config screens follow the newly active PHP.
                        *state.php_config_manager.lock().await = PhpConfigManager::new();
                    }
                    state
                        .add_log(format!(
                            "[TOOLS] Switched {} to {} ({}).",
                            outcome.tool_id, outcome.version, outcome.install_path
                        ))
                        .await;
                    HttpResponse::ok_json(&outcome)
                }
                Ok(Err(e)) => HttpResponse::error(500, &format!("Switch failed: {e}")),
                Err(e) => HttpResponse::error(500, &format!("Switch task failed: {e}")),
            }
        }

        ("POST", "/api/tools/uninstall") => {
            let payload: ToolPathPayload = match serde_json::from_slice(&req.body) {
                Ok(p) => p,
                Err(e) => return HttpResponse::error(400, &format!("Invalid JSON payload: {e}")),
            };
            let store = state.tool_store.lock().await.clone();
            let record = match store.find_by_path(&payload.id, &payload.path) {
                Ok(Some(r)) => r,
                Ok(None) => return HttpResponse::error(404, "Installed version not found"),
                Err(e) => return HttpResponse::error(500, &format!("Tool query error: {e}")),
            };
            let label = format!("{} {}", record.display_name, record.version);
            match tokio::task::spawn_blocking(move || ToolInstaller::uninstall(&record, &store))
                .await
            {
                Ok(Ok(())) => {
                    state.add_log(format!("[TOOLS] Uninstalled {label}.")).await;
                    HttpResponse::ok_msg(&format!("{label} uninstalled"))
                }
                Ok(Err(e)) => HttpResponse::error(400, &format!("{e}")),
                Err(e) => HttpResponse::error(500, &format!("Uninstall task failed: {e}")),
            }
        }

        ("GET", "/api/jobs") => HttpResponse::ok_json(&state.jobs.list()),

        ("GET", "/api/env") => {
            let store = state.tool_store.lock().await.clone();
            match EnvScope::write_scripts(&store) {
                Ok(scripts) => HttpResponse::ok_json(&scripts),
                Err(e) => HttpResponse::error(500, &format!("Env script error: {e}")),
            }
        }

        ("POST", "/api/env/terminal") => {
            let store = state.tool_store.lock().await.clone();
            let cwd = req
                .query
                .get("cwd")
                .map(PathBuf::from)
                .filter(|p| p.is_dir());
            match EnvScope::open_terminal(&store, cwd.as_deref()) {
                Ok(()) => {
                    state.add_log("[ENV] Opened Dotnet terminal.").await;
                    HttpResponse::ok_msg("Terminal opened")
                }
                Err(e) => HttpResponse::error(500, &format!("Failed to open terminal: {e}")),
            }
        }

        ("GET", "/api/hosts") => match HostsFileManager::read_entries_from_default() {
            Ok(entries) => HttpResponse::ok_json(&entries),
            Err(e) => HttpResponse::error(500, &format!("Hosts read error: {e}")),
        },

        ("POST", "/api/hosts/add") => {
            let mut ip = req.query.get("ip").cloned();
            let mut hostname = req.query.get("hostname").cloned();

            if let Ok(payload) = serde_json::from_slice::<HostEntryPayload>(&req.body) {
                if let Some(i) = payload.ip {
                    ip = Some(i);
                }
                if let Some(h) = payload.hostname {
                    hostname = Some(h);
                }
            }

            let ip = ip.unwrap_or_else(|| "127.0.0.1".to_string());
            let hostname = hostname.unwrap_or_default().trim().to_string();

            if hostname.is_empty() {
                return HttpResponse::error(400, "Hostname is required");
            }
            if !HostsFileManager::is_valid_hostname(&hostname) {
                return HttpResponse::error(400, "Invalid hostname format");
            }

            match HostsFileManager::add_or_update_default(&ip, &hostname) {
                Ok(_) => {
                    state
                        .add_log(format!("Added/updated hosts entry: {ip} -> {hostname}"))
                        .await;
                    HttpResponse::ok_msg(&format!("Hosts entry '{hostname}' saved"))
                }
                Err(e) => HttpResponse::error(500, &format!("Failed to save host entry: {e}")),
            }
        }

        ("POST", "/api/hosts/delete") => {
            let mut hostname = req.query.get("hostname").cloned();
            if hostname.is_none() {
                if let Ok(payload) = serde_json::from_slice::<HostEntryPayload>(&req.body) {
                    hostname = payload.hostname;
                }
            }

            let hostname = hostname.unwrap_or_default().trim().to_string();
            if hostname.is_empty() {
                return HttpResponse::error(400, "Hostname is required");
            }

            match HostsFileManager::remove_entry_default(&hostname) {
                Ok(_) => {
                    state
                        .add_log(format!("Removed hosts entry: {hostname}"))
                        .await;
                    HttpResponse::ok_msg(&format!("Hosts entry '{hostname}' deleted"))
                }
                Err(e) => HttpResponse::error(500, &format!("Failed to delete host entry: {e}")),
            }
        }

        ("POST", "/api/hosts/toggle") => {
            let hostname = req
                .query
                .get("hostname")
                .map(|s| s.as_str())
                .unwrap_or("")
                .trim();
            let enable = req.query.get("enable").map(|s| s == "true").unwrap_or(true);

            if hostname.is_empty() {
                return HttpResponse::error(400, "Hostname is required");
            }

            match HostsFileManager::toggle_entry_default(hostname, enable) {
                Ok(_) => {
                    state
                        .add_log(format!("Toggled hosts entry '{hostname}': enable={enable}"))
                        .await;
                    HttpResponse::ok_msg(&format!("Hosts entry '{hostname}' updated"))
                }
                Err(e) => HttpResponse::error(500, &format!("Failed to toggle host entry: {e}")),
            }
        }

        ("GET", "/api/hosts/raw") => match HostsFileManager::read_raw_hosts() {
            Ok(content) => HttpResponse::ok_json(&serde_json::json!({ "content": content })),
            Err(e) => HttpResponse::error(500, &format!("Hosts raw read error: {e}")),
        },

        ("POST", "/api/hosts/raw") => match serde_json::from_slice::<RawTextPayload>(&req.body) {
            Ok(payload) => match HostsFileManager::save_raw_hosts(&payload.content) {
                Ok(_) => {
                    state.add_log("Saved raw Windows hosts file.").await;
                    HttpResponse::ok_msg("Hosts file saved successfully")
                }
                Err(e) => HttpResponse::error(500, &format!("Failed to save hosts file: {e}")),
            },
            Err(e) => HttpResponse::error(400, &format!("Invalid JSON payload: {e}")),
        },

        ("GET", "/api/php/info") => {
            let pcm = state.php_config_manager.lock().await;
            HttpResponse::ok_json(&pcm.get_runtime_info())
        }

        ("GET", "/api/php/config") => {
            let pcm = state.php_config_manager.lock().await;
            HttpResponse::ok_json(&pcm.get_common_settings())
        }

        ("POST", "/api/php/config") => {
            let pcm = state.php_config_manager.lock().await;
            if let Ok(payload) = serde_json::from_slice::<PhpConfigUpdatePayload>(&req.body) {
                if let Some(map) = payload.settings {
                    match pcm.update_settings(&map) {
                        Ok(_) => {
                            state
                                .add_log(format!(
                                    "Updated {} PHP configuration settings.",
                                    map.len()
                                ))
                                .await;
                            return HttpResponse::ok_msg("PHP settings saved");
                        }
                        Err(e) => {
                            return HttpResponse::error(
                                500,
                                &format!("Failed to save PHP settings: {e}"),
                            )
                        }
                    }
                }
                if let (Some(k), Some(v)) = (payload.key, payload.value) {
                    match pcm.update_setting(&k, &v) {
                        Ok(_) => {
                            state
                                .add_log(format!("Updated PHP setting '{k}' = '{v}'."))
                                .await;
                            return HttpResponse::ok_msg(&format!("Setting '{k}' saved"));
                        }
                        Err(e) => {
                            return HttpResponse::error(
                                500,
                                &format!("Failed to update setting '{k}': {e}"),
                            )
                        }
                    }
                }
            }

            let key = req.query.get("key").map(|s| s.as_str()).unwrap_or("");
            let val = req.query.get("value").map(|s| s.as_str()).unwrap_or("");
            if !key.is_empty() {
                match pcm.update_setting(key, val) {
                    Ok(_) => {
                        state
                            .add_log(format!("Updated PHP setting '{key}' = '{val}'."))
                            .await;
                        HttpResponse::ok_msg(&format!("Setting '{key}' saved"))
                    }
                    Err(e) => {
                        HttpResponse::error(500, &format!("Failed to update setting '{key}': {e}"))
                    }
                }
            } else {
                HttpResponse::error(400, "Missing setting parameters")
            }
        }

        ("GET", "/api/php/ini") => {
            let pcm = state.php_config_manager.lock().await;
            match pcm.get_raw_ini() {
                Ok(content) => HttpResponse::ok_json(&serde_json::json!({ "content": content })),
                Err(e) => HttpResponse::error(500, &format!("php.ini read error: {e}")),
            }
        }

        ("POST", "/api/php/ini") => match serde_json::from_slice::<RawTextPayload>(&req.body) {
            Ok(payload) => {
                let pcm = state.php_config_manager.lock().await;
                match pcm.save_raw_ini(&payload.content) {
                    Ok(_) => {
                        state.add_log("Saved raw php.ini configuration.").await;
                        HttpResponse::ok_msg("php.ini saved successfully")
                    }
                    Err(e) => HttpResponse::error(500, &format!("Failed to save php.ini: {e}")),
                }
            }
            Err(e) => HttpResponse::error(400, &format!("Invalid JSON payload: {e}")),
        },

        ("GET", "/api/php/extensions") => {
            let pcm = state.php_config_manager.lock().await;
            match pcm.get_available_extensions() {
                Ok(exts) => HttpResponse::ok_json(&exts),
                Err(e) => HttpResponse::error(500, &format!("PHP extensions read error: {e}")),
            }
        }

        ("POST", "/api/php/toggle-extension") => {
            let name = req.query.get("name").map(|s| s.as_str()).unwrap_or("");
            let enable = req
                .query
                .get("enable")
                .map(|s| s == "true")
                .unwrap_or(false);
            let pcm = state.php_config_manager.lock().await;

            match pcm.toggle_extension(name, enable) {
                Ok(_) => {
                    state
                        .add_log(format!(
                            "PHP extension '{name}' set to {}.",
                            if enable { "enabled" } else { "disabled" }
                        ))
                        .await;
                    HttpResponse::ok_msg(&format!("Extension '{name}' updated"))
                }
                Err(e) => HttpResponse::error(500, &format!("Extension toggle error: {e}")),
            }
        }

        ("POST", "/api/php/preset") => {
            let name = req
                .query
                .get("name")
                .map(|s| s.as_str())
                .unwrap_or("development");
            let pcm = state.php_config_manager.lock().await;

            match pcm.apply_preset(name) {
                Ok(msg) => {
                    state
                        .add_log(format!("PHP preset '{name}' applied: {msg}."))
                        .await;
                    HttpResponse::ok_msg(&format!("PHP preset '{name}' applied"))
                }
                Err(e) => HttpResponse::error(500, &format!("PHP preset error: {e}")),
            }
        }

        ("GET", "/api/ports") => match get_active_tcp_listeners() {
            Ok(table) => HttpResponse::ok_json(&table),
            Err(e) => HttpResponse::error(500, &format!("TCP table error: {e}")),
        },

        ("GET", "/api/shadow") => match PathShadowAnalyzer::analyze(None, None) {
            Ok(results) => HttpResponse::ok_json(&results),
            Err(e) => HttpResponse::error(500, &format!("Shadow analysis error: {e}")),
        },

        ("GET", "/api/logs") => {
            let logs = state.logs.lock().await;
            HttpResponse::ok_json(&*logs)
        }

        ("POST", "/api/logs/clear") => {
            let mut logs = state.logs.lock().await;
            logs.clear();
            HttpResponse::ok_msg("Logs cleared")
        }

        ("POST", "/api/app/restore") => {
            if let Some(ref proxy) = state.event_loop_proxy {
                let _ = proxy.send_event(dotnet_windows::tray::TrayEvent::OpenDashboard);
            }
            state
                .add_log("[APP] Duplicate instance launched - restored main window to foreground.")
                .await;
            HttpResponse::ok_msg("Application window restored")
        }

        ("POST", "/api/app/exit") => {
            if let Some(ref proxy) = state.event_loop_proxy {
                let _ = proxy.send_event(dotnet_windows::tray::TrayEvent::Exit);
            }
            HttpResponse::ok_msg("Exiting")
        }

        ("GET", "/api/update/check") => {
            let target = req
                .query
                .get("ver")
                .cloned()
                .filter(|v| !v.trim().is_empty());
            match dotnet_core::selfupdate::check(target.as_deref()).await {
                Ok(info) => {
                    let mut json = serde_json::to_value(&info).unwrap_or_default();
                    json["current"] = dotnet_core::selfupdate::CURRENT_VERSION.into();
                    HttpResponse::ok_json(&json)
                }
                Err(e) => HttpResponse::error(502, &format!("Update check failed: {e}")),
            }
        }

        ("POST", "/api/update/apply") => {
            let target = req
                .query
                .get("ver")
                .cloned()
                .filter(|v| !v.trim().is_empty());
            let info = match dotnet_core::selfupdate::check(target.as_deref()).await {
                Ok(i) => i,
                Err(e) => return HttpResponse::error(502, &format!("Update check failed: {e}")),
            };
            if info.relation == "same" {
                return HttpResponse::error(409, &format!("Already on {}", info.tag));
            }
            let dir = match dotnet_core::selfupdate::install_dir() {
                Ok(d) => d,
                Err(e) => return HttpResponse::error(500, &e.to_string()),
            };
            state
                .add_log(format!("[UPDATE] Installing {}...", info.tag))
                .await;
            match dotnet_core::selfupdate::apply(&info, &dir, |_| {}).await {
                Ok(n) => {
                    state
                        .add_log(format!(
                            "[UPDATE] Installed {} ({n} files). Restarting...",
                            info.tag
                        ))
                        .await;
                    restart_app(&dir, state.event_loop_proxy.as_ref());
                    HttpResponse::ok_msg(&format!("Updated to {}. Restarting...", info.tag))
                }
                Err(e) => {
                    state.add_log(format!("[UPDATE] Failed: {e}")).await;
                    HttpResponse::error(500, &format!("Update failed: {e}"))
                }
            }
        }

        ("GET", "/api/autostart") => {
            let enabled = dotnet_windows::AutostartManager::is_autostart_enabled();
            let res = serde_json::json!({ "enabled": enabled });
            HttpResponse::ok_json(&res)
        }

        ("POST", "/api/autostart") => {
            let enable = req
                .query
                .get("enable")
                .map(|s| s == "true" || s == "1")
                .unwrap_or(true);

            if enable {
                if let Ok(exe_path) = std::env::current_exe() {
                    let parent = exe_path.parent().unwrap_or(&exe_path);
                    let ico = parent.join("app.ico");
                    let ico_opt = if ico.exists() {
                        Some(ico.as_path())
                    } else {
                        None
                    };
                    let _ = dotnet_windows::AutostartManager::enable_autostart(&exe_path, ico_opt);
                }
            } else {
                let _ = dotnet_windows::AutostartManager::disable_autostart();
            }

            let enabled = dotnet_windows::AutostartManager::is_autostart_enabled();
            let res = serde_json::json!({ "enabled": enabled, "status": "ok" });
            HttpResponse::ok_json(&res)
        }

        _ => HttpResponse::error(404, "Endpoint not found"),
    }
}

/// Relaunch the (freshly replaced) executable after this process exits, then ask this
/// process to quit. The delay lets the old instance release the dashboard port first.
fn restart_app(
    dir: &Path,
    proxy: Option<&tao::event_loop::EventLoopProxy<dotnet_windows::tray::TrayEvent>>,
) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let exe = dir.join("dotnet-app.exe");
    let _ = std::process::Command::new("cmd")
        .raw_arg(format!(
            "/C ping -n 4 127.0.0.1 >nul & start \"\" \"{}\" --minimized",
            exe.display()
        ))
        .current_dir(dir)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    if let Some(proxy) = proxy {
        let _ = proxy.send_event(dotnet_windows::tray::TrayEvent::Exit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_http_request_get() {
        let raw = b"GET /api/status HTTP/1.1\r\nHost: localhost:4040\r\n\r\n";
        let req = parse_http_request(raw).unwrap();
        assert_eq!(req.method, "GET");
        assert_eq!(req.path, "/api/status");
        assert!(req.query.is_empty());
    }

    #[test]
    fn test_parse_http_request_query_params() {
        let raw = b"POST /api/services/action?id=nginx&action=start HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 0\r\n\r\n";
        let req = parse_http_request(raw).unwrap();
        assert_eq!(req.method, "POST");
        assert_eq!(req.path, "/api/services/action");
        assert_eq!(req.query.get("id").map(|s| s.as_str()), Some("nginx"));
        assert_eq!(req.query.get("action").map(|s| s.as_str()), Some("start"));
    }

    #[test]
    fn test_percent_decode_query() {
        let raw = b"POST /api/hosts/delete?hostname=my%20site.test&x=a+b HTTP/1.1\r\n\r\n";
        let req = parse_http_request(raw).unwrap();
        assert_eq!(req.query.get("hostname").unwrap(), "my site.test");
        assert_eq!(req.query.get("x").unwrap(), "a b");
        assert_eq!(percent_decode("C%3A%5Ctools%5Cnode"), "C:\\tools\\node");
        assert_eq!(percent_decode("100%"), "100%");
    }

    #[tokio::test]
    async fn test_tools_overview_lists_specs() {
        let state = create_test_dashboard_state();
        let req = HttpRequest {
            method: "GET".to_string(),
            path: "/api/tools".to_string(),
            ..Default::default()
        };
        let res = route_request(&req, &state).await;
        assert_eq!(res.status_code, 200);
        let body = String::from_utf8(res.body).unwrap();
        assert!(body.contains("\"id\":\"node\""));
        assert!(body.contains("\"installable\":true"));
    }

    #[test]
    fn test_http_response_bytes() {
        let res = HttpResponse::ok_msg("hello world");
        let bytes = res.to_bytes();
        let str_res = String::from_utf8(bytes).unwrap();
        assert!(str_res.starts_with("HTTP/1.1 200 OK"));
        assert!(str_res.contains("application/json"));
        assert!(str_res.contains("hello world"));
    }

    #[test]
    fn test_parse_http_post_with_body() {
        let raw = b"POST /api/projects/add HTTP/1.1\r\nContent-Type: application/json\r\nContent-Length: 18\r\n\r\n{\"path\":\"C:\\\\app\"}";
        let req = parse_http_request(raw).unwrap();
        assert_eq!(req.method, "POST");
        assert_eq!(req.path, "/api/projects/add");
        assert_eq!(req.body, b"{\"path\":\"C:\\\\app\"}");
    }

    #[tokio::test]
    async fn test_route_get_dashboard_html() {
        let state = create_test_dashboard_state();
        let req = HttpRequest {
            method: "GET".to_string(),
            path: "/".to_string(),
            ..Default::default()
        };
        let res = route_request(&req, &state).await;
        assert_eq!(res.status_code, 200);
        assert_eq!(res.content_type, "text/html; charset=utf-8");
        assert!(res.body.len() > 1000);
    }

    #[tokio::test]
    async fn test_route_get_status_json() {
        let state = create_test_dashboard_state();
        let req = HttpRequest {
            method: "GET".to_string(),
            path: "/api/status".to_string(),
            ..Default::default()
        };
        let res = route_request(&req, &state).await;
        assert_eq!(res.status_code, 200);
        assert_eq!(res.content_type, "application/json");

        let body_str = String::from_utf8(res.body).unwrap();
        assert!(body_str.contains("\"status\":\"online\""));
        assert!(body_str.contains("\"services_total\":6"));
    }

    #[tokio::test]
    async fn test_route_get_services() {
        let state = create_test_dashboard_state();
        let req = HttpRequest {
            method: "GET".to_string(),
            path: "/api/services".to_string(),
            ..Default::default()
        };
        let res = route_request(&req, &state).await;
        assert_eq!(res.status_code, 200);

        let body_str = String::from_utf8(res.body).unwrap();
        assert!(body_str.contains("Nginx Web Server"));
        assert!(body_str.contains("PHP FastCGI Engine"));
    }

    #[tokio::test]
    async fn test_route_not_found() {
        let state = create_test_dashboard_state();
        let req = HttpRequest {
            method: "GET".to_string(),
            path: "/api/nonexistent_endpoint".to_string(),
            ..Default::default()
        };
        let res = route_request(&req, &state).await;
        assert_eq!(res.status_code, 404);
    }

    #[tokio::test]
    async fn test_route_hosts_and_php_endpoints() {
        let state = create_test_dashboard_state();

        // 1. GET /api/hosts
        let req = HttpRequest {
            method: "GET".to_string(),
            path: "/api/hosts".to_string(),
            ..Default::default()
        };
        let res = route_request(&req, &state).await;
        assert_eq!(res.status_code, 200);

        // 2. GET /api/php/info
        let req = HttpRequest {
            method: "GET".to_string(),
            path: "/api/php/info".to_string(),
            ..Default::default()
        };
        let res = route_request(&req, &state).await;
        assert_eq!(res.status_code, 200);

        // 3. GET /api/php/config
        let req = HttpRequest {
            method: "GET".to_string(),
            path: "/api/php/config".to_string(),
            ..Default::default()
        };
        let res = route_request(&req, &state).await;
        assert_eq!(res.status_code, 200);
        let body_str = String::from_utf8(res.body).unwrap();
        assert!(body_str.contains("memory_limit"));
    }

    fn create_test_dashboard_state() -> DashboardState {
        let temp_dir = tempfile::tempdir().unwrap();
        let base = temp_dir.path().to_path_buf();

        let process_tracker = Arc::new(Mutex::new(
            dotnet_core::services::process_tracker::ProcessTracker::with_path(
                base.join("running-processes.json"),
            ),
        ));
        let profile_store = Arc::new(Mutex::new(
            dotnet_core::services::profile_store::ProfileStore::with_path(
                base.join("profiles.json"),
            ),
        ));
        let service_manager = Arc::new(AppServiceManager::new(
            process_tracker,
            profile_store.clone(),
            None,
        ));
        let project_manager = Arc::new(Mutex::new(
            dotnet_core::services::project_manager::ProjectManager::with_paths(
                base.join("projects.json"),
                base.join("legacy.json"),
            ),
        ));
        let tool_store = Arc::new(Mutex::new(
            dotnet_core::installation::store::InstalledToolStore::with_path(
                base.join("installed-tools.json"),
            ),
        ));
        let php_config_manager = Arc::new(Mutex::new(
            dotnet_core::services::php_config_manager::PhpConfigManager::with_paths(
                base.join("php"),
                base.join("php").join("php.ini"),
            ),
        ));

        DashboardState {
            service_manager,
            project_manager,
            profile_store,
            tool_store,
            php_config_manager,
            logs: Arc::new(Mutex::new(Vec::new())),
            jobs: JobRegistry::default(),
            port: 4040,
            event_loop_proxy: None,
        }
    }
}
