use axum::{
    body::Body,
    http::{Request, StatusCode},
    routing::{get, post},
    Json, Router,
};
use comfyui_api_proxy::{
    api::routes, comfyui::client::ComfyUIClient, workflow::manager::WorkflowManager,
};
use serde_json::{json, Value};
use tower::ServiceExt;

async fn app() -> Router {
    let upstream = Router::new()
        .route(
            "/system_stats",
            get(|| async { Json(json!({"system": {}})) }),
        )
        .route(
            "/queue",
            get(|| async { Json(json!({"queue_running":[],"queue_pending":[]})) }),
        )
        .route("/interrupt", post(|| async { StatusCode::OK }));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(
        axum::Server::from_tcp(listener)
            .unwrap()
            .serve(upstream.into_make_service()),
    );
    routes::setup_routes(ComfyUIClient::new(format!("http://{addr}")))
}

async fn body_json(response: axum::response::Response) -> Value {
    serde_json::from_slice(&hyper::body::to_bytes(response.into_body()).await.unwrap()).unwrap()
}

#[tokio::test]
async fn health_and_readiness_are_distinct() {
    let app = app().await;
    assert_eq!(
        app.clone()
            .oneshot(Request::get("/healthz").body(Body::empty()).unwrap())
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        app.oneshot(Request::get("/readyz").body(Body::empty()).unwrap())
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn jobs_and_interrupt_proxy_upstream() {
    let app = app().await;
    let jobs = app
        .clone()
        .oneshot(Request::get("/jobs").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(body_json(jobs).await["queue_pending"], json!([]));
    assert_eq!(
        app.oneshot(
            Request::post("/jobs/interrupt")
                .body(Body::empty())
                .unwrap()
        )
        .await
        .unwrap()
        .status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn workflow_names_cannot_escape_storage() {
    let dir = std::env::temp_dir().join(format!("dev-art-{}", uuid::Uuid::new_v4()));
    let mut manager = WorkflowManager::with_prompts_dir(&dir);
    assert!(manager
        .add_workflow(Some("../escape".into()), Some(json!({})))
        .await
        .is_err());
    manager
        .add_workflow(Some("safe_flow".into()), Some(json!({"prompt":{}})))
        .await
        .unwrap();
    assert!(dir.join("safe_flow.json").exists());
    std::fs::remove_dir_all(dir).unwrap();
}
