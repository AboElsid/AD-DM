use std::sync::Arc;

use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use tower_http::cors::{Any, CorsLayer};

use crate::manager::DownloadManager;
use crate::models::{DownloadRequest, FolderRequest, IdRequest};

#[derive(Debug, Deserialize)]
struct ExtHelloRequest {
    #[serde(default)]
    browser: String,
    #[serde(default)]
    version: String,
}

pub fn build_router(manager: Arc<DownloadManager>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/ping", get(ping))
        .route("/api/ext-hello", post(ext_hello))
        .route("/api/state", get(get_state))
        .route("/download", post(enqueue_download))
        .route("/api/cancel", post(cancel_task))
        .route("/api/remove", post(remove_task))
        .route("/api/clear", post(clear_finished))
        .route("/api/open-folder", post(open_folder))
        .layer(cors)
        .with_state(manager)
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

async fn get_state(State(mgr): State<Arc<DownloadManager>>) -> impl IntoResponse {
    Json(mgr.get_state())
}

async fn enqueue_download(
    State(mgr): State<Arc<DownloadManager>>,
    Json(req): Json<DownloadRequest>,
) -> impl IntoResponse {
    if req.url.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, Json(json!({ "error": "missing url" })));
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
