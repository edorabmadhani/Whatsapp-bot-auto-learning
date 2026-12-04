use laravel::prelude::*;
use serde_json::json;


pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.fallback(async || {
        (
            laravel::http::StatusCode::NOT_FOUND,
            Json(json!({ "success": false, "data": null, "message": "Tidak ditemukan" })),
        )
    });
}
