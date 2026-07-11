//! Central error definitions used across the crate.
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("HTTP client error: {0}")]
    HttpClient(#[from] reqwest::Error),

    #[error("JSON serialization error: {0}")]
    JsonSerialization(#[from] serde_json::Error),

    #[error("Prompt construction error: {0}")]
    PromptConstruction(String),

    #[error("ComfyUI error: {0}")]
    ComfyUI(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Workflow management error: {0}")]
    WorkflowManagement(String),

    #[error("Static drive polling error: {0}")]
    StaticDrivePolling(String),
}

pub type AppResult<T> = Result<T, AppError>;

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = match self {
            AppError::PromptConstruction(_)
            | AppError::WorkflowManagement(_)
            | AppError::Config(_) => StatusCode::BAD_REQUEST,
            AppError::HttpClient(_) | AppError::ComfyUI(_) => StatusCode::BAD_GATEWAY,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, Json(json!({"error": self.to_string()}))).into_response()
    }
}
