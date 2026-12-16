#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(windows)]
mod activity;
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod engine_setup;
#[cfg(windows)]
mod install;
#[cfg(unix)]
mod unix_setup;
#[cfg(target_os = "linux")]
mod linux_tray;
#[cfg(target_os = "macos")]
mod mac_tray;
mod media;
mod mcp;
mod releases;
mod settings;
mod source;
mod transfer;
#[cfg(windows)]
mod update;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::{path::PathBuf, sync::Arc, time::Duration};
use tokio::sync::{Mutex, oneshot};
use tower_http::cors::CorsLayer;

type Shared = Arc<App>;
type ApiResult<T> = Result<Json<T>, ApiError>;
const HOST: &str = "127.0.0.1:38741";
const TOOL_PATH: &str = "/en/tools/media-downloads";
const SITE_ORIGIN: &str = "https://tools.olzi.dev";
const HTTPS_PREVIEW_ORIGIN: &str = "https://127.0.0.1:3443";
const DEV_ORIGIN: &str = "http://127.0.0.1:3000";
const IDLE_LIMIT: Duration = Duration::from_secs(10 * 60);

struct App {
    origin: HeaderValue,
    local_desktop: bool,
    resident: bool,
    secret: [u8; 32],
    pairing: Mutex<Option<String>>,
    engines: media::Engines,
    work: Mutex<Work>,
    stop: tokio::sync::Notify,
}

#[derive(Default)]
struct Work {
    streams: Arc<()>,
    last_activity: Option<std::time::Instant>,
    #[cfg(windows)]
    last_page: Option<std::time::Instant>,
    stopping: bool,
    settings_open: bool,
    analysis: Option<media::Analysis>,
    status: JobStatus,
    cancel: Option<oneshot::Sender<()>>,
    file: Option<Arc<media::ReadyFile>>,
    ticket: Option<(String, std::time::Instant)>,
}

impl Work {
    fn can_exit(&self) -> bool {
        if self.settings_open {
            return false;
        }
        !self.status.busy() && Arc::strong_count(&self.streams) == 1
    }

    #[cfg(any(windows, test))]
    fn can_update(&self) -> bool {
        // The visible download page discovers the helper every 30 seconds.
        // Leave headroom for scheduling delays and gaps between queued items.
        #[cfg(windows)]
        if self.last_page.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
            return false;
        }
        // A scheduled restart must also preserve the user's current selection.
        !self.settings_open && self.analysis.is_none() && self.idle_for_update()
    }

    #[cfg(any(windows, test))]
    fn idle_for_update(&self) -> bool {
        !self.stopping
            && !self.status.busy()
            && Arc::strong_count(&self.streams) == 1
            && self.file.is_none()
    }
}

#[derive(Default, Clone, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
enum JobStatus {
    #[default]
    Idle,
    Analyzing,
    Downloading,
    Processing,
    Ready {
        name: String,
        #[serde(rename = "fileId")]
        file_id: String,
    },
    Done {
        name: String,
    },
    Failed {
        code: &'static str,
    },
    Cancelled,
}

impl JobStatus {
    fn busy(&self) -> bool {
        matches!(self, Self::Analyzing | Self::Downloading | Self::Processing)
    }
}

struct ApiError(StatusCode, &'static str);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({ "code": self.1 }))).into_response()
    }
}

#[derive(Deserialize)]
struct PairRequest {
    challenge: String,
    proof: Option<String>,
}

fn sha256(input: impl std::io::Read) -> std::io::Result<(u64, String)> {
    use sha2::Digest;
    use std::io::{BufRead, BufReader};

    let mut reader = BufReader::with_capacity(64 * 1024, input);
    let mut digest = Sha256::new();
    let mut size = 0u64;
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            return Ok((size, hex::encode(digest.finalize())));
        }
        let n = chunk.len();
        digest.update(chunk);
        size += n as u64;
        reader.consume(n);
    }
}

#[test]
fn hashes_empty_and_multi_buffer_inputs() {
    use sha2::Digest;
    for len in [0, 65536, 65537, 150000] {
        let data = vec![0x42u8; len];
        let expected = hex::encode(Sha256::digest(&data));
        assert_eq!(sha256(&data[..]).unwrap(), (len as u64, expected));
    }
}

fn mac(secret: &[u8], purpose: &str, challenge: &str) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret).expect("HMAC accepts any key length");
    mac.update(purpose.as_bytes());
    mac.update(b":");
    mac.update(challenge.as_bytes());
    mac
}

async fn pair(
    State(app): State<Shared>,
    Json(data): Json<PairRequest>,
) -> ApiResult<serde_json::Value> {
    if data.challenge.len() != 64 || !data.challenge.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(ApiError(StatusCode::BAD_REQUEST, "pairing"));
    }
    // A window opened from the tray has the launch secret but a fresh nonce.
    // Keep the original session valid for work already running in another tab.
    let verified = if let Some(proof) = &data.proof {
        let valid = proof.len() == 64
            && hex::decode(proof).is_ok_and(|bytes| {
                mac(&app.secret, "client", &data.challenge)
                    .verify_slice(&bytes)
                    .is_ok()
            });
        if !valid {
            return Err(ApiError(StatusCode::FORBIDDEN, "pairing"));
        }
        true
    } else {
        false
    };
    let mut pairing = app.pairing.lock().await;
    if let Some(active) = pairing.as_ref().filter(|active| **active != data.challenge) {
        if !verified {
            return Err(ApiError(StatusCode::CONFLICT, "pairing"));
        }
        let binding = format!("{}:{active}", data.challenge);
        let proof = hex::encode(mac(&app.secret, "resume", &binding).finalize().into_bytes());
        return Ok(Json(serde_json::json!({
            "protocol": 1, "proof": proof, "sessionChallenge": active
        })));
    }
    let proof = hex::encode(
        mac(&app.secret, "server", &data.challenge)
            .finalize()
            .into_bytes(),
    );
    *pairing = Some(data.challenge);
    Ok(Json(serde_json::json!({ "protocol": 1, "proof": proof })))
}

async fn info(State(app): State<Shared>) -> Json<serde_json::Value> {
    #[cfg(windows)]
    if app.resident {
        app.work.lock().await.last_page = Some(std::time::Instant::now());
    }
    Json(serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"), "protocol": 2, "desktop": app.resident,
        "platforms": source::PLATFORMS,
        "audioFormats": media::AUDIO_FORMATS,
        "tracks": true,
        "videoFormats": ["mp4", "mkv"]
    }))
}

// Only desktop sessions accept the exact origin selected at startup.
// CLI sessions require the fragment and HMAC handshake.
async fn reconnect(
    State(app): State<Shared>,
    Json(data): Json<PairRequest>,
) -> ApiResult<serde_json::Value> {
    if !app.resident
        || data.challenge.len() != 64
        || !data.challenge.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err(ApiError(StatusCode::FORBIDDEN, "pairing"));
    }
    let mut pairing = app.pairing.lock().await;
    let challenge = pairing.get_or_insert(data.challenge);
    let token = hex::encode(
        mac(&app.secret, "session", challenge)
            .finalize()
            .into_bytes(),
    );
    Ok(Json(serde_json::json!({ "token": token })))
}

async fn quit(State(app): State<Shared>, headers: HeaderMap) -> StatusCode {
    let mut work = app.work.lock().await;
    // Setup must also preserve a file that became ready between status and quit.
    if !work.can_exit() || (headers.contains_key("x-olzi-install")
        && (work.file.is_some() || (work.analysis.is_some() && matches!(work.status, JobStatus::Idle)))) {
        return StatusCode::CONFLICT;
    }
    work.stopping = true;
    app.stop.notify_one();
    StatusCode::NO_CONTENT
}

async fn protect(State(app): State<Shared>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    if headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        != Some(HOST)
        || (headers.get(header::ORIGIN) != Some(&app.origin)
            && !(headers.get(header::ORIGIN).is_none()
                && request.uri().path().starts_with("/v1/file/")))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let path = request.uri().path();
    if !matches!(path, "/v1/pair" | "/v1/info" | "/v1/connect")
        && !path.starts_with("/v1/file/")
        && !authorized(&app, headers).await
    {
        return ApiError(StatusCode::UNAUTHORIZED, "pairing").into_response();
    }
    let mut response = next.run(request).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn authorized(app: &App, headers: &HeaderMap) -> bool {
    let Some(token) = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .filter(|value| value.len() == 64)
        .and_then(|value| hex::decode(value).ok())
    else {
        return false;
    };
    app.pairing.lock().await.as_ref().is_some_and(|challenge| {
        mac(&app.secret, "session", challenge)
            .verify_slice(&token)
            .is_ok()
    })
}

#[derive(Deserialize)]
struct InspectRequest {
    url: String,
    #[serde(default)]
    preview: bool,
    #[serde(default)]
    matroska: bool,
    #[serde(default)]
    tracks: bool,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Inspection {
    Legacy(Vec<media::Profile>),
    Detailed {
        profiles: Vec<media::Profile>,
        #[serde(skip_serializing_if = "Option::is_none")]
        preview: Option<media::Preview>,
        #[serde(skip_serializing_if = "Option::is_none")]
        tracks: Option<media::Tracks>,
    },
}

async fn inspect(
    State(app): State<Shared>,
    Json(data): Json<InspectRequest>,
) -> ApiResult<Inspection> {
    let url = source::parse(&data.url).ok_or(ApiError(StatusCode::BAD_REQUEST, "invalidLink"))?;
    let (cancel, cancelled) = oneshot::channel();
    {
        let mut work = app.work.lock().await;
        if work.stopping || work.status.busy() {
            return Err(ApiError(StatusCode::CONFLICT, "busy"));
        }
        work.analysis = None;
        work.file = None;
        work.ticket = None;
        work.status = JobStatus::Analyzing;
        work.cancel = Some(cancel);
    }
    // Let the work finish and release the slot if the browser disconnects.
    tokio::spawn(async move {
        let result = tokio::select! {
            _ = cancelled => Err("cancelled"),
            result = tokio::time::timeout(Duration::from_secs(90), app.engines.inspect(url, data.preview, data.matroska, data.tracks)) => {
                result.unwrap_or(Err("timeout"))
            }
        };
        let mut work = app.work.lock().await;
        work.last_activity = Some(std::time::Instant::now());
        work.cancel = None;
        work.status = JobStatus::Idle;
        match result {
            Ok((analysis, preview)) => {
                let profiles = analysis.profiles.clone();
                let tracks = data.tracks.then(|| analysis.tracks.clone());
                work.analysis = Some(analysis);
                Ok(Json(if preview.is_some() || tracks.is_some() {
                    Inspection::Detailed { profiles, preview, tracks }
                } else {
                    Inspection::Legacy(profiles)
                }))
            }
            Err(code) => Err(ApiError(StatusCode::UNPROCESSABLE_ENTITY, code)),
        }
    })
    .await
    .map_err(|_| ApiError(StatusCode::INTERNAL_SERVER_ERROR, "engine"))?
}

#[derive(Deserialize)]
struct DownloadRequest {
    profile: String,
    #[serde(default)]
    browser: bool,
    #[serde(default)]
    tracks: media::Selection,
}

async fn download(
    State(app): State<Shared>,
    Json(data): Json<DownloadRequest>,
) -> ApiResult<JobStatus> {
    let (cancel, cancelled) = oneshot::channel();
    let (analysis, profile) = {
        let mut work = app.work.lock().await;
        if work.stopping || work.status.busy() {
            return Err(ApiError(StatusCode::CONFLICT, "busy"));
        }
        let analysis = work
            .analysis
            .clone()
            .ok_or(ApiError(StatusCode::BAD_REQUEST, "analysisExpired"))?;
        let profile = analysis
            .profile(&data.profile)
            .ok_or(ApiError(StatusCode::BAD_REQUEST, "analysisExpired"))?;
        work.ticket = None;
        work.file = None;
        work.status = JobStatus::Downloading;
        work.cancel = Some(cancel);
        (analysis, profile)
    };
    tokio::spawn(async move {
        let result = tokio::select! {
            _ = cancelled => Err("cancelled"),
            result = tokio::time::timeout(Duration::from_secs(45 * 60), app.engines.download(&analysis, &profile, &data.tracks, data.browser, async {
                app.work.lock().await.status = JobStatus::Processing;
            })) => result.unwrap_or(Err("timeout")),
        };
        let mut work = app.work.lock().await;
        work.last_activity = Some(std::time::Instant::now());
        work.cancel = None;
        work.status = match result {
            Ok(media::Output::Disk(name)) => JobStatus::Done { name },
            // Different videos can have the same title, even in two open tabs.
            Ok(media::Output::Browser(file)) => match getrandom::u64() {
                Ok(id) => {
                    let name = file.name.clone();
                    work.file = Some(Arc::new(file));
                    JobStatus::Ready { name, file_id: format!("{id:016x}") }
                }
                Err(_) => JobStatus::Failed { code: "engine" },
            },
            Err("cancelled") => JobStatus::Cancelled,
            Err(code) => JobStatus::Failed { code },
        };
    });
    Ok(Json(JobStatus::Downloading))
}

async fn status(State(app): State<Shared>) -> Json<JobStatus> {
    Json(app.work.lock().await.status.clone())
}

async fn cancel(State(app): State<Shared>) -> StatusCode {
    if let Some(cancel) = app.work.lock().await.cancel.take() {
        let _ = cancel.send(());
    }
    StatusCode::NO_CONTENT
}

#[cfg(target_os = "windows")]
fn open_browser(url: &str) -> std::io::Result<()> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let wide: Vec<u16> = url.encode_utf16().chain([0]).collect();
    // The URL is built from an internal origin. ShellExecute opens the default URL handler.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            null(),
            wide.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize <= 32 {
        return Err(std::io::Error::other("Could not open browser"));
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn open_browser(url: &str) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    let browser = "/usr/bin/open";
    #[cfg(target_os = "linux")]
    let browser = "xdg-open";
    std::process::Command::new(browser).arg(url).spawn()?;
    Ok(())
}

fn default_download_dir() -> Option<PathBuf> {
    let configured = dirs::download_dir();
    // Minimal Linux desktops may not define XDG_DOWNLOAD_DIR. Never create
    // directories on startup or override an explicitly configured location.
    #[cfg(target_os = "linux")]
    let configured = configured.or_else(|| {
        let fallback = dirs::home_dir()?.join("Downloads");
        fallback.is_dir().then_some(fallback)
    });
    configured
}

// Downloads and encoding happen in separate processes, not on runtime workers.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let first = std::env::args_os().nth(1).unwrap_or_else(|| "--desktop".into());
    #[cfg(windows)]
    if install::replacing() {
        // Do not reopen an old binary between the final check and replacement.
        return Err("Installation in progress".into());
    }
    if first == "--mcp" || first == "--mcp-preview" {
        return mcp::serve(first == "--mcp-preview");
    }
    #[cfg(unix)]
    if first == "--prepare-engines" {
        println!("{}", unix_setup::prepare()?.display());
        return Ok(());
    }
    #[cfg(windows)]
    if first == "--prepare-engines" {
        return engine_setup::prepare();
    }
    #[cfg(windows)]
    if first == "--prepare-install" {
        let mut args = std::env::args_os().skip(2);
        let target = args.next().ok_or("Missing installation path")?;
        let preview = match args.next().as_deref().and_then(|v| v.to_str()) {
            Some("--background-preview") => true,
            Some("--background") => false,
            _ => return Err("Missing installation channel".into()),
        };
        std::process::exit(install::prepare(target.as_ref(), preview));
    }
    // The packager must ask the actual binary, not infer capability from its environment.
    #[cfg(windows)]
    if first == "--update-capability" {
        let preview = std::env::args_os().nth(2).is_some_and(|s| s == "--preview");
        println!("{}", if update::key(preview).is_some() { "signed" } else { "disabled" });
        return Ok(());
    }
    if first == "--settings" || first == "--settings-preview" {
        settings::show(
            first == "--settings-preview",
            std::env::args_os()
                .nth(2)
                .is_some_and(|a| a == "--from-tray"),
            std::env::args_os().nth(2).is_some_and(|a| a == "--mcp-setup"),
        )?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        if matches!(
            first.to_str(),
            Some(
                "--desktop"
                    | "--desktop-preview"
                    | "--from-preview-page"
                    | "--background"
                    | "--background-preview"
            )
        ) {
            return mac_tray::run();
        }
        serve(None)
    }
    #[cfg(not(target_os = "macos"))]
    serve()
}

#[tokio::main(flavor = "current_thread")]
async fn serve(
    #[cfg(target_os = "macos")] proxy: Option<mac_tray::Proxy>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next().unwrap_or_else(|| "--desktop".into());
    let from_page = first == "--from-preview-page" || first == "--from-page";
    let background = first == "--background-preview" || first == "--background";
    let preview = first == "--desktop-preview"
        || first == "--from-preview-page"
        || (background && first == "--background-preview");
    let desktop = first == "--desktop" || from_page || preview || background;
    let (page_origin, engines) = if desktop {
        let exe = std::env::current_exe()?;
        (
            if preview { DEV_ORIGIN } else { SITE_ORIGIN },
            exe.parent()
                .ok_or("Missing application directory")?
                .join("engines"),
        )
    } else if first == "--https-preview" {
        let engines = args
            .next()
            .map(PathBuf::from)
            .ok_or("Missing engines directory")?;
        (HTTPS_PREVIEW_ORIGIN, engines)
    } else {
        (DEV_ORIGIN, PathBuf::from(first))
    };
    let output = if desktop {
        media::Destination::Desktop { preview }
    } else {
        let path = args.next().map(PathBuf::from)
            .or_else(default_download_dir)
            .ok_or("Download directory unavailable")?;
        media::Destination::Fixed(path.canonicalize()?)
    };
    let origin = HeaderValue::from_static(page_origin);
    let listener = match tokio::net::TcpListener::bind(HOST).await {
        Ok(listener) => listener,
        Err(e) if desktop && e.kind() == std::io::ErrorKind::AddrInUse => {
            if !from_page && !background {
                if preview {
                    open_browser(&format!("{page_origin}{TOOL_PATH}"))?;
                }
                #[cfg(windows)]
                if !preview {
                    desktop::open_existing();
                }
            }
            return Ok(());
        }
        Err(e) => return Err(e.into()),
    };
    let mut secret = [0; 32];
    getrandom::fill(&mut secret).map_err(|_| "Failed to get secure randomness")?;
    #[cfg(unix)]
    let engines = if desktop && !preview {
        unix_setup::prepare()?
    } else {
        engines
    };
    let engines = media::Engines::new(engines, output)?;
    let cors = CorsLayer::new()
        .allow_origin(origin.clone())
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE]);
    let link = format!("{page_origin}{TOOL_PATH}#pair={}", hex::encode(secret));
    if background || from_page {
        // Login and automatic updates never open a browser window.
    } else if desktop {
        open_browser(&format!("{page_origin}{TOOL_PATH}"))?;
    } else {
        println!("Open this temporary link in your browser:");
        println!("{link}");
    }
    let app = Arc::new(App {
        origin,
        local_desktop: preview,
        resident: desktop,
        stop: tokio::sync::Notify::new(),
        secret,
        pairing: Mutex::new(None),
        engines,
        work: Mutex::new(Work::default()),
    });
    let url = if desktop {
        format!("{page_origin}{TOOL_PATH}")
    } else {
        link
    };
    #[cfg(target_os = "linux")]
    let indicator = if desktop {
        linux_tray::start(app.clone(), url).await
    } else {
        None
    };
    #[cfg(target_os = "macos")]
    if let Some(proxy) = proxy {
        proxy
            .send_event(mac_tray::Event::Ready(app.clone(), url))
            .map_err(|_| "Menu unavailable")?;
    }
    #[cfg(windows)]
    let tray = if desktop {
        let tray = desktop::start(app.clone(), url)?;
        tokio::spawn(update::monitor(app.clone()));
        Some(tray)
    } else {
        None
    };
    let router = Router::new()
        .route("/v1/info", get(info))
        .route("/v1/connect", post(reconnect))
        .route("/v1/quit", post(quit))
        .route("/v1/ticket", post(transfer::ticket))
        .route("/v1/file/{ticket}", get(transfer::stream))
        .route("/v1/pair", post(pair))
        .route("/v1/inspect", post(inspect))
        .route("/v1/download", post(download))
        .route("/v1/status", get(status))
        .route("/v1/cancel", post(cancel))
        .layer(DefaultBodyLimit::max(4096))
        .layer(middleware::from_fn_with_state(app.clone(), protect))
        .layer(cors)
        .with_state(app.clone());
    let server = axum::serve(listener, router).with_graceful_shutdown(async move {
        tokio::select! {
            _ = app.stop.notified() => {},
            _ = tokio::signal::ctrl_c() => {},
            _ = transfer::expire(&app, IDLE_LIMIT) => {},
        }
    });
    server.await?;
    #[cfg(target_os = "linux")]
    if let Some(indicator) = indicator {
        indicator.shutdown().await;
    }
    #[cfg(windows)]
    if let Some(tray) = tray {
        tray.close();
    }
    Ok(())
}
