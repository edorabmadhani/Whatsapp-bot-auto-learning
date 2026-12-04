use laravel::auth::Auth;
use laravel::auth::social::{self, Provider};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::config::services::Ultiwa;
use crate::http::balasan;
use serde_json::json;

use crate::models::User;

pub fn superadmin(email: &str) -> bool {
    let target = laravel::config()
        .section::<Ultiwa>()
        .superadmin_email
        .clone()
        .unwrap_or_default();
    let target = target.trim();
    !target.is_empty() && target.eq_ignore_ascii_case(email.trim())
}

fn redirect_aman(nilai: &str) -> Option<String> {
    if nilai.starts_with('/') && !nilai.starts_with("//") {
        Some(nilai.to_owned())
    } else {
        None
    }
}

fn ambil_query(uri: &str, kunci: &str) -> Option<String> {
    let query = uri.split_once('?')?.1;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=')
            && k == kunci
        {
            return Some(urldecode(v));
        }
    }
    None
}

fn urldecode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => out.push(b),
                    Err(_) => out.push(bytes[i]),
                }
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub async fn google(session: Session, request: Request) -> laravel::Result<Redirect> {
    if let Some(target) = ambil_query(&request.uri().to_string(), "redirect")
        .and_then(|v| redirect_aman(&v))
    {
        session.put("ultiwa_redirect", target);
    }
    social::redirect(Provider::GOOGLE)
}

pub async fn callback(auth: Auth<User>, session: Session) -> laravel::Result<Redirect> {
    let profile = match social::user(Provider::GOOGLE).await {
        Ok(profile) => profile,
        Err(_) => return Ok(Redirect::to("/masuk?galat=akses")),
    };

    let linked = User::first_where(
        User::provider.eq(&profile.provider) & User::provider_id.eq(&profile.id),
    )
    .await?;

    let user = match linked {
        Some(user) => Some(user),
        None => {
            let Some(email) = profile.verified_email() else {
                return Ok(Redirect::to("/masuk?galat=akses"));
            };
            if !superadmin(&email) {
                return Ok(Redirect::to("/masuk?galat=akses"));
            }
            if let Some(mut existing) = User::first_where(User::email.eq(email)).await? {
                update!(existing { provider: &profile.provider, provider_id: &profile.id }).await?;
                Some(existing)
            } else {
                let user = create!(User {
                    name: profile.name.as_deref().unwrap_or(email),
                    email: email,
                    email_verified_at: laravel::now(),
                    provider: &profile.provider,
                    provider_id: &profile.id,
                })
                .await?;
                Some(user)
            }
        }
    };

    let Some(user) = user else {
        return Ok(Redirect::to("/masuk?galat=akses"));
    };

    auth.login(&user).remember(true).await?;

    let target = session
        .get::<String>("ultiwa_redirect")
        .and_then(|v| redirect_aman(&v))
        .unwrap_or_else(|| "/".to_owned());

    Ok(Redirect::to(&target))
}

pub async fn saya(auth: Auth<User>) -> Response {
    match auth.user().await {
        Ok(Some(user)) => balasan::ok(json!({
            "id": user.id.to_string(),
            "created_at": user.created_at.to_string(),
            "updated_at": user.updated_at.to_string(),
            "nama": user.name,
            "email": user.email,
            "peran": "superadmin",
            "aktif": true,
        }))
        .into_response(),
        _ => balasan::galat(401, "Belum masuk"),
    }
}

pub async fn keluar(auth: Auth<User>) -> Response {
    let _ = auth.logout().await;
    StatusCode::NO_CONTENT.into_response()
}
