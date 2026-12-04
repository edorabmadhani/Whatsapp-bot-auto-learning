use laravel::auth::Auth;
use laravel::prelude::*;

use crate::http::balasan;
use crate::http::handlers::usaha::wajib_login;
use crate::models::User;

pub async fn index(auth: Auth<User>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    match crate::ringkasan::hitung().await {
        Ok(v) => balasan::ok(v).into_response(),
        Err(_) => balasan::galat(500, "Ringkasan tidak bisa dibaca"),
    }
}
