use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::kirim::{GalatKirim, KlienKirim};
use crate::models::{KoneksiKirim, Nomor, User, samarkan};

async fn wajib_login(auth: &Auth<User>) -> Result<User, Response> {
    match auth.user().await {
        Ok(Some(user)) => Ok(user),
        _ => Err(balasan::galat(401, "Belum masuk")),
    }
}

fn ringkasan(k: &KoneksiKirim) -> serde_json::Value {
    json!({
        "id": k.id,
        "nomor": k.nomor,
        "api_key": samarkan(&k.api_key),
        "cakupan": k.cakupan_list(),
    })
}

#[laravel::input]
#[validate(anyone)]
pub struct SimpanKirim {
    #[validate(required)]
    pub api_key: String,
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<SimpanKirim>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }

    let profil = match KlienKirim::baru(&input.api_key).saya().await {
        Ok(p) => p,
        Err(GalatKirim::KeyDitolak) => {
            return balasan::galat(422, "API key Kirim ditolak");
        }
        Err(GalatKirim::TakTerjangkau) => {
            return balasan::galat(502, "Kirim tidak bisa dihubungi");
        }
        Err(GalatKirim::Lain(pesan)) => return balasan::galat(502, &pesan),
    };

    let cakupan_json = serde_json::to_string(&profil.cakupan).unwrap_or_else(|_| "[]".into());

    let hasil = async {
        if let Some(mut ada) =
            KoneksiKirim::first_where(KoneksiKirim::nomor.eq(profil.nomor.as_str())).await?
        {
            update!(ada { api_key: input.api_key.as_str(), cakupan: cakupan_json.as_str() }).await?;
            Ok::<_, laravel::Error>(ada)
        } else {
            let secret = laravel::str::random(64);
            create!(KoneksiKirim {
                nomor: profil.nomor.as_str(),
                api_key: input.api_key.as_str(),
                webhook_secret: secret.as_str(),
                cakupan: cakupan_json.as_str(),
                dibuat_pada: laravel::now(),
            })
            .await
        }
    }
    .await;

    if let Ok(k) = &hasil {
        let _ = Nomor::dari_koneksi(k).await;
    }
    match hasil {
        Ok(k) => (
            StatusCode::CREATED,
            balasan::ok(ringkasan(&k)),
        )
            .into_response(),
        Err(_) => balasan::galat(500, "Koneksi Kirim tidak bisa disimpan"),
    }
}

pub async fn index(auth: Auth<User>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    match KoneksiKirim::query().get().await {
        Ok(semua) => {
            let daftar: Vec<_> = semua.iter().map(ringkasan).collect();
            balasan::ok(daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Koneksi Kirim tidak bisa dibaca"),
    }
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    if let Err(r) = wajib_login(&auth).await {
        return r;
    }
    // Tangkap id nomor dulu: FK null_on_delete menghapus tautannya saat koneksi dihapus.
    let nomor_terkait = Nomor::first_where(Nomor::koneksi_kirim_id.eq(id))
        .await
        .ok()
        .flatten()
        .map(|n| n.id);
    match KoneksiKirim::find(id).await {
        Ok(Some(k)) => match k.delete().await {
            Ok(_) => {
                if let Some(nid) = nomor_terkait {
                    let _ = Nomor::tandai_terputus(nid).await;
                }
                StatusCode::NO_CONTENT.into_response()
            }
            Err(_) => balasan::galat(500, "Koneksi Kirim tidak bisa dihapus"),
        },
        Ok(None) => balasan::galat(404, "Koneksi Kirim tidak ditemukan"),
        Err(_) => balasan::galat(500, "Koneksi Kirim tidak bisa dibaca"),
    }
}
