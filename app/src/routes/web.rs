use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{masuk, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route.get("/api/auth/google", masuk::google);
    route.get("/auth/google/callback", masuk::callback);
    route.get("/api/auth/saya", masuk::saya);
    route.post("/api/auth/keluar", masuk::keluar);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
