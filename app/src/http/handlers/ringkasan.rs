use laravel::auth::Auth;
use laravel::prelude::*;

use crate::akses_login;
use crate::http::balasan;
use crate::http::tenant::PeranTenant;
use crate::models::User;

pub async fn index(auth: Auth<User>) -> Response {
    let akses = akses_login!(auth);
    let lingkup = akses.ids(PeranTenant::Staf);
    match crate::ringkasan::hitung(lingkup.as_deref()).await {
        Ok(v) => balasan::ok(v).into_response(),
        Err(_) => balasan::galat(500, "Ringkasan tidak bisa dibaca"),
    }
}
