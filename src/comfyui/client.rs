//! Thin HTTP client for ComfyUI endpoints.
//!
//! - `queue_prompt` posts a prompt JSON to `/prompt`.
//! - `get_image` proxies to `/view?filename=...` and returns raw bytes.
//! - `get_history` fetches `/history` as JSON.
use crate::error::{AppError, AppResult};
use reqwest::Client;
use serde_json::Value;
use std::time::Duration;

#[derive(Clone)]
pub struct ComfyUIClient {
    client: Client,
    base_url: String,
}

impl ComfyUIClient {
    pub fn new(base_url: String) -> Self {
        let base = base_url.trim_end_matches('/').to_string();
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(30))
            .build()
            .expect("failed to build reqwest client");
        ComfyUIClient {
            client,
            base_url: base,
        }
    }

    pub async fn ready(&self) -> AppResult<()> {
        let response = self
            .client
            .get(format!("{}/system_stats", self.base_url))
            .send()
            .await?;
        if response.status().is_success() {
            Ok(())
        } else {
            Err(AppError::ComfyUI(format!(
                "readiness returned {}",
                response.status()
            )))
        }
    }

    pub async fn get_queue(&self) -> AppResult<Value> {
        self.get_json("queue").await
    }

    pub async fn interrupt(&self) -> AppResult<Value> {
        let response = self
            .client
            .post(format!("{}/interrupt", self.base_url))
            .send()
            .await?;
        if response.status().is_success() {
            Ok(serde_json::json!({"status":"interrupted"}))
        } else {
            Err(AppError::ComfyUI(format!(
                "interrupt returned {}",
                response.status()
            )))
        }
    }

    async fn get_json(&self, path: &str) -> AppResult<Value> {
        let response = self
            .client
            .get(format!("{}/{}", self.base_url, path))
            .send()
            .await?;
        if response.status().is_success() {
            Ok(response.json().await?)
        } else {
            Err(AppError::ComfyUI(format!(
                "{} returned {}",
                path,
                response.status()
            )))
        }
    }

    /// Queue a prompt with ComfyUI.
    ///
    /// Expects a JSON document compatible with ComfyUI's `/prompt` endpoint.
    /// Returns the JSON response from ComfyUI on success.
    pub async fn queue_prompt(&self, prompt: Value) -> AppResult<Value> {
        let url = format!("{}/prompt", self.base_url);
        tracing::info!("Sending prompt to ComfyUI at URL: {}", url);
        tracing::debug!("Prompt payload: {:?}", prompt);

        let response = self
            .client
            .post(&url)
            .json(&prompt)
            .send()
            .await
            .map_err(AppError::HttpClient)?;

        if response.status().is_success() {
            let json = response.json().await.map_err(AppError::HttpClient)?;
            tracing::info!("Successfully queued prompt. Response: {:?}", json);
            Ok(json)
        } else {
            let status = response.status();
            let error_body = response
                .text()
                .await
                .unwrap_or_else(|_| "Unable to read error body".to_string());
            let error_message = format!(
                "Failed to queue prompt. Status: {}, Body: {}",
                status, error_body
            );
            tracing::error!("{}", error_message);
            Err(AppError::ComfyUI(error_message))
        }
    }

    /// Fetch image bytes by filename via ComfyUI's `/view` endpoint.
    pub async fn get_image(&self, filename: &str) -> AppResult<Vec<u8>> {
        let url = format!("{}/view", self.base_url);
        let response = self
            .client
            .get(&url)
            .query(&[("filename", filename)])
            .send()
            .await
            .map_err(AppError::HttpClient)?;

        if response.status().is_success() {
            response
                .bytes()
                .await
                .map(|b| b.to_vec())
                .map_err(AppError::HttpClient)
        } else {
            Err(AppError::ComfyUI(format!(
                "Failed to get image: {:?}",
                response.status()
            )))
        }
    }

    /// Retrieve ComfyUI execution history as JSON.
    pub async fn get_history(&self) -> AppResult<Value> {
        let url = format!("{}/history", self.base_url);
        let response = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(AppError::HttpClient)?;

        if response.status().is_success() {
            response.json().await.map_err(AppError::HttpClient)
        } else {
            Err(AppError::ComfyUI(format!(
                "Failed to get history: {:?}",
                response.status()
            )))
        }
    }

    // Add more methods for other ComfyUI API endpoints here

    /// List model categories available from ComfyUI `/models` endpoint.
    pub async fn get_model_categories(&self) -> AppResult<Value> {
        let url = format!("{}/models", self.base_url);
        let response = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(AppError::HttpClient)?;
        if response.status().is_success() {
            response.json().await.map_err(AppError::HttpClient)
        } else {
            Err(AppError::ComfyUI(format!(
                "Failed to list model categories: {:?}",
                response.status()
            )))
        }
    }

    /// List models within a category from `/models/<category>`.
    pub async fn get_models_in_category(&self, category: &str) -> AppResult<Value> {
        // Basic validation: allow alphanumeric, underscore, and hyphen only
        if !category
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(AppError::ComfyUI("Invalid model category".to_string()));
        }
        let url = format!("{}/models/{}", self.base_url, category);
        let response = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(AppError::HttpClient)?;
        if response.status().is_success() {
            response.json().await.map_err(AppError::HttpClient)
        } else {
            Err(AppError::ComfyUI(format!(
                "Failed to list models in '{}': {:?}",
                category,
                response.status()
            )))
        }
    }

    /// Convenience for `/models/checkpoints` which is the source for `ckpt_name` values.
    pub async fn get_checkpoints(&self) -> AppResult<Value> {
        self.get_models_in_category("checkpoints").await
    }
}
