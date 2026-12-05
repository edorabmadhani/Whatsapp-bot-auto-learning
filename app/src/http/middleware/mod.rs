use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde_json::json;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}

/// Tangkap respons 5xx untuk jalur /api/* ke log error terpusat
/// (sumber `api`). Hanya status >= 500 yang dicatat — 4xx adalah
/// kesalahan klien, bukan error sistem. Pencatatan berjalan di latar
/// dan tidak pernah mengubah respons.
#[middleware]
pub async fn catat_galat_api(request: Request, next: Next) -> Response {
    let metode = request.method().to_string();
    let jalur = request.uri().path().to_owned();
    let response = next.run(request).await;
    let status = response.status().as_u16();
    if status >= 500 && jalur.starts_with("/api/") {
        crate::log_error::catat_latar(
            crate::log_error::ERROR,
            crate::log_error::API,
            format!("{metode} {jalur} membalas {status}"),
            Some(json!({ "metode": metode, "jalur": jalur, "status": status })),
            None,
            None,
        );
    }
    response
}
