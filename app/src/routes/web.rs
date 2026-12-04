use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{kirim, masuk, pengaturan, tautan, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.get("/api/auth/google", masuk::google);
    route.get("/auth/google/callback", masuk::callback);
    route.get("/api/auth/saya", masuk::saya);
    route.post("/api/auth/keluar", masuk::keluar);
    route.get("/masuk/tautan/{nonce}", tautan::buka);
    route.get("/api/pengaturan", pengaturan::index);
    route.patch("/api/pengaturan", pengaturan::update);
    route.post("/api/kirim", kirim::store);
    route.get("/api/kirim", kirim::index);
    route.delete("/api/kirim/{id}", kirim::destroy);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
