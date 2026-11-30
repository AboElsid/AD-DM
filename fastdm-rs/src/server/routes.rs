use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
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
        .route("/api/ext-hello", post(ext_hello))
        .route("/api/state", get(get_state))
        .route("/download", post(enqueue_download))
        .route("/api/batch", post(enqueue_batch))
        .route("/api/show", post(show_window))
        .route("/api/cancel", post(cancel_task))
        .route("/api/remove", post(remove_task))
        .route("/api/clear", post(clear_finished))
        .route("/api/open-folder", post(open_folder))
        .layer(cors)
        .layer(middleware::from_fn(check_bridge_origin))
        .with_state(manager)
}

fn is_extension(origin: &HeaderValue) -> bool {
    origin.to_str().is_ok_and(|value| value.starts_with("chrome-extension://"))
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
}

async fn enqueue_batch(
    State(mgr): State<Arc<DownloadManager>>,
    Json(req): Json<BatchRequest>,
) -> impl IntoResponse {
    let links = collect_batch_links(&req.links);
    if links.is_empty() || links.len() > MAX_BATCH_LINKS {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "Expected 1 to 100 unique HTTP(S) links" })));
    }
    let requests = links.into_iter().map(|url| DownloadRequest {
        url,
        mode: "Direct File (8x)".into(),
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
    Json(req): Json<DownloadRequest>,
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
