use laravel::prelude::*;
use serde_json::json;

pub async fn show() -> Json<serde_json::Value> {
    Json(json!({ "app": "WaBotLearning", "laravel": laravel::VERSION }))
}
