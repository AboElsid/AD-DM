use std::sync::Arc;

use axum::{
    extract::{Path, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;

use crate::browser_session::BrowserDownload;
use tower_http::cors::{AllowOrigin, Any, CorsLayer};

use crate::manager::DownloadManager;
use crate::models::{collect_batch_links, DownloadRequest, FolderRequest, IdRequest, MAX_BATCH_LINKS};

#[derive(Debug, Deserialize)]
struct ExtHelloRequest {
    #[serde(default)]
    browser: String,
    #[serde(default)]
    version: String,
}

pub fn build_router(manager: Arc<DownloadManager>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(|origin, _| is_extension(origin)))
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/ping", get(ping))
        .route("/extension-setup/{browser}", get(extension_setup))
        .route("/api/ext-hello", post(ext_hello))
        .route("/api/state", get(get_state))
        .route("/download", post(enqueue_download))
        .route("/api/media-resolutions", post(media_resolutions))
        .route("/api/browser-download", post(enqueue_browser_download))
        .route("/api/download-handoff", post(|| async { StatusCode::GONE }))
        .route("/api/direct-download-link", post(accept_direct_download_link))
        .route("/api/batch", post(enqueue_batch))
        .route("/api/refresh/pending", post(pending_refreshes))
        .route("/api/refresh/complete", post(complete_refresh))
        .route("/api/show", post(show_window))
        .route("/api/cancel", post(cancel_task))
        .route("/api/remove", post(remove_task))
        .route("/api/clear", post(clear_finished))
        .route("/api/open-folder", post(open_folder))
        .layer(cors)
        .layer(middleware::from_fn(check_bridge_origin))
        .with_state(manager)
}

async fn extension_setup(Path(browser): Path<String>) -> impl IntoResponse {
    let extensions_url = match browser.as_str() {
        "chrome" => "chrome://extensions/",
        "edge" => "edge://extensions/",
        "brave" => "brave://extensions/",
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let folder = tokio::task::spawn_blocking(crate::extension_detect::resolve_extension_dir)
        .await.ok().flatten();
    let folder = folder.as_ref().and_then(|path| path.to_str()).unwrap_or_default();
    let escaped_folder = folder.replace('&', "&amp;").replace('<', "&lt;")
        .replace('>', "&gt;").replace('"', "&quot;");
    let html = include_str!("extension_setup.html")
        .replace("{{EXTENSIONS_URL}}", extensions_url)
        .replace("{{EXTENSION_FOLDER}}", &escaped_folder);
    (
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::CONTENT_SECURITY_POLICY, "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"),
            (header::REFERRER_POLICY, "no-referrer"),
        ],
        Html(html),
    ).into_response()
}

fn is_extension(origin: &HeaderValue) -> bool {
    origin.to_str().is_ok_and(|value| value.starts_with("chrome-extension://"))
}

fn extension_origin(headers: &HeaderMap) -> Option<&str> {
    let origin = headers.get(header::ORIGIN)?.to_str().ok()?;
    let id = origin.strip_prefix("chrome-extension://")?;
    (id.len() == 32 && id.bytes().all(|byte| (b'a'..=b'p').contains(&byte))).then_some(origin)
}

#[derive(Deserialize)]
struct MediaResolutionRequest {
    url: String,
    referer: Option<String>,
}

fn media_probe_url(value: &str) -> Option<reqwest::Url> {
    if value.len() > 4096 {
        return None;
    }
    let url = reqwest::Url::parse(value).ok()?;
    if !matches!(url.scheme(), "http" | "https") || !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    let host = url.domain()?.trim_end_matches('.');
    (host.contains('.') && !host.ends_with(".localhost") && !host.ends_with(".local")).then_some(url)
}

async fn media_resolutions(
    State(manager): State<Arc<DownloadManager>>,
    headers: HeaderMap,
    Json(request): Json<MediaResolutionRequest>,
) -> impl IntoResponse {
    if extension_origin(&headers).is_none() {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(url) = media_probe_url(&request.url) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let referer = request.referer.as_deref().and_then(media_probe_url);
    match crate::engines::media::available_resolutions(&manager, url, referer).await {
        Some(resolutions) => Json(json!({ "resolutions": resolutions })).into_response(),
        None => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

async fn pending_refreshes(
    State(manager): State<Arc<DownloadManager>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let Some(origin) = extension_origin(&headers) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    Json(manager.pending_link_refreshes(origin)).into_response()
}

#[derive(Deserialize)]
struct LinkRefresh {
    id: String,
    url: String,
}

async fn complete_refresh(
    State(manager): State<Arc<DownloadManager>>,
    headers: HeaderMap,
    Json(refresh): Json<LinkRefresh>,
) -> StatusCode {
    let Some(origin) = extension_origin(&headers) else {
        return StatusCode::FORBIDDEN;
    };
    if manager.refresh_link(&refresh.id, &refresh.url, Some(origin)) {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::CONFLICT
    }
}

async fn accept_direct_download_link(
    State(manager): State<Arc<DownloadManager>>,
    headers: HeaderMap,
    Json(link): Json<super::download_handoff::DirectDownloadLink>,
) -> impl IntoResponse {
    let Some(origin) = extension_origin(&headers) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    match link.accept(manager, origin).await {
        Ok(id) => Json(json!({ "status": "accepted", "id": id })).into_response(),
        Err(status) => status.into_response(),
    }
}

async fn enqueue_browser_download(
    State(manager): State<Arc<DownloadManager>>,
    headers: HeaderMap,
    Json(download): Json<BrowserDownload>,
) -> impl IntoResponse {
    let Some(origin) = extension_origin(&headers) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let Some((request, session)) = download.into_download(origin) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let id = manager.enqueue_browser_download(request, session);
    Json(json!({ "status": "queued", "id": id })).into_response()
}

async fn check_bridge_origin(request: Request, next: Next) -> axum::response::Response {
    let expected_host = format!("{}:{}", crate::config::BRIDGE_HOST, crate::config::BRIDGE_PORT);
    let host = request.headers().get(header::HOST).and_then(|value| value.to_str().ok());
    let origin = request.headers().get(header::ORIGIN);
    if host != Some(expected_host.as_str()) || origin.is_some_and(|value| !is_extension(value)) {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(request).await
}

#[derive(Deserialize)]
struct BatchRequest {
    links: String,
    #[serde(default)]
    page_url: String,
}

async fn enqueue_batch(
    State(mgr): State<Arc<DownloadManager>>,
    headers: HeaderMap,
    Json(req): Json<BatchRequest>,
) -> impl IntoResponse {
    let links = collect_batch_links(&req.links);
    if links.is_empty() || links.len() > MAX_BATCH_LINKS {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Expected 1 to 100 unique HTTP(S) links" })));
    }
    let origin = extension_origin(&headers).unwrap_or_default();
    let page_url = crate::link_refresh::web_url(&req.page_url).map(String::from).unwrap_or_default();
    let requests = links.into_iter().map(|url| DownloadRequest {
        url,
        mode: "Direct File (8x)".into(),
        page_url: page_url.clone(),
        referer: page_url.clone(),
        extension_origin: origin.to_owned(),
        ..DownloadRequest::default()
    }).collect();
    let ids = mgr.enqueue_batch(requests);
    (StatusCode::OK, Json(json!({ "status": "queued", "ids": ids })))
}

async fn ping() -> impl IntoResponse {
    Json(json!({ "status": "ok", "app": "AD-DM-Rust-Native" }))
}

async fn ext_hello(
    State(mgr): State<Arc<DownloadManager>>,
    Json(req): Json<ExtHelloRequest>,
) -> impl IntoResponse {
    let browser = if req.browser.trim().is_empty() {
        "Browser".to_string()
    } else {
        req.browser
    };
    let version = if req.version.trim().is_empty() {
        "2.0.0".to_string()
    } else {
        req.version
    };
    mgr.mark_extension_seen(browser, version);
    Json(json!({ "status": "ok" }))
}

async fn show_window(State(mgr): State<Arc<DownloadManager>>) -> StatusCode {
    mgr.request_window();
    StatusCode::NO_CONTENT
}

async fn get_state(State(mgr): State<Arc<DownloadManager>>) -> impl IntoResponse {
    Json(mgr.queue_state())
}

async fn enqueue_download(
    State(mgr): State<Arc<DownloadManager>>,
    headers: HeaderMap,
    Json(mut req): Json<DownloadRequest>,
) -> impl IntoResponse {
    if collect_batch_links(&req.url).len() != 1 || req.url.contains(['\r', '\n']) {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Expected an HTTP(S) URL" })));
    }
    if mgr.get_live_extension().is_none() {
        mgr.mark_extension_seen("Browser".to_string(), "2.0.0".to_string());
    }
    if req.open_only {
        mgr.set_pending_url(req.url);
        return (StatusCode::OK, Json(json!({ "status": "opened" })));
    }
    req.extension_origin = extension_origin(&headers).unwrap_or_default().to_owned();
    let id = mgr.enqueue(req);
    (StatusCode::OK, Json(json!({ "status": "queued", "id": id })))
}

async fn cancel_task(
    State(mgr): State<Arc<DownloadManager>>,
    Json(req): Json<IdRequest>,
) -> impl IntoResponse {
    mgr.cancel_task(&req.id);
    Json(json!({ "ok": true }))
}

async fn remove_task(
    State(mgr): State<Arc<DownloadManager>>,
    Json(req): Json<IdRequest>,
) -> impl IntoResponse {
    mgr.remove_task(&req.id);
    Json(json!({ "ok": true }))
}

async fn clear_finished(State(mgr): State<Arc<DownloadManager>>) -> impl IntoResponse {
    mgr.clear_finished();
    Json(json!({ "ok": true }))
}

async fn open_folder(
    State(mgr): State<Arc<DownloadManager>>,
    Json(req): Json<FolderRequest>,
) -> impl IntoResponse {
    let path = req.path.unwrap_or_else(|| mgr.get_download_dir());
    let _ = std::process::Command::new("explorer").arg(&path).spawn();
    Json(json!({ "ok": true }))
}
