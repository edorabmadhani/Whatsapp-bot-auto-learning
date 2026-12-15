use laravel::auth::Auth;
use laravel::http::StatusCode;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::http::tenant::PeranTenant;
use crate::kirim::{GalatKirim, KlienKirim};
use crate::models::{KoneksiKirim, Nomor, User, samarkan};
use crate::{akses_login, saring_tenant};

fn ringkasan(k: &KoneksiKirim) -> serde_json::Value {
    json!({
        "id": k.id,
        "usaha_id": k.usaha_id,
        "nomor": k.nomor,
        "api_key": samarkan(&k.api_key),
        "cakupan": k.cakupan_list(),
        "webhook_secret": samarkan(&k.webhook_secret),
    })
}

#[laravel::input]
#[validate(anyone)]
pub struct SimpanKirim {
    #[validate(required)]
    pub api_key: String,
    /// Usaha pemilik koneksi (BYOK). Wajib untuk tenant dengan lebih dari
    /// satu usaha; superadmin platform boleh kosong (koneksi platform).
    pub usaha_id: Option<u64>,
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<SimpanKirim>) -> Response {
    let akses = akses_login!(auth);
    let usaha_id = match input.usaha_id {
        Some(id) => {
            if let Err(r) = akses.wajib(id, PeranTenant::Admin) {
                return r;
            }
            Some(id)
        }
        None if akses.platform => None,
        None => match akses.ids(PeranTenant::Admin).as_deref() {
            Some([satu]) => Some(*satu),
            _ => return balasan::galat(422, "usaha_id wajib diisi"),
        },
    };
    // Mode terbatas: tolak sebelum menghubungi API Kirim.
    if let Err(d) = crate::kuota::pastikan_aktif_opt(usaha_id).await {
        return balasan::galat(402, &d.0);
    }
    if !crate::batas::izinkan(
        &format!("kirim_koneksi:{}", akses.user.email),
        10,
        std::time::Duration::from_secs(600),
    ) {
        return balasan::galat(429, "Terlalu banyak percobaan; coba lagi nanti");
    }

    let profil = match KlienKirim::baru(&input.api_key).saya().await {
        Ok(p) => p,
        Err(GalatKirim::KeyDitolak) => {
            return balasan::galat(422, "API key Kirim ditolak");
        }
        Err(GalatKirim::TakTerjangkau) => {
            return balasan::galat(502, "Kirim tidak bisa dihubungi, coba lagi beberapa saat lagi");
        }
        Err(GalatKirim::Lain(pesan)) => return balasan::galat(502, &pesan),
    };

    let cakupan_json = serde_json::to_string(&profil.cakupan).unwrap_or_else(|_| "[]".into());
    let daftar_json = profil.daftar_json();

    let ada = match KoneksiKirim::first_where(KoneksiKirim::nomor.eq(profil.nomor.as_str())).await {
        Ok(a) => a,
        Err(_) => return balasan::galat(500, "Koneksi Kirim tidak bisa disimpan"),
    };
    match &ada {
        // Nomor yang sudah dikoneksikan tenant lain tidak boleh ditimpa
        // atau diklaim ulang; jawaban tidak membocorkan siapa pemiliknya.
        Some(k) if !akses.boleh_opt(k.usaha_id, PeranTenant::Admin) => {
            return balasan::galat(422, "Nomor tidak dapat dipakai (sudah terdaftar)");
        }
        Some(_) => {}
        None => {
            if let Some(uid) = usaha_id {
                if let Err(d) = crate::kuota::cek_nomor(uid).await {
                    return balasan::galat(402, &d.0);
                }
            }
        }
    }

    let hasil = async {
        if let Some(mut ada) = ada {
            update!(ada {
                api_key: input.api_key.as_str(),
                cakupan: cakupan_json.as_str(),
                daftar_nomor: Some(daftar_json.clone())
            })
            .await?;
            Ok::<_, laravel::Error>(ada)
        } else {
            let secret = laravel::str::random(64);
            create!(KoneksiKirim {
                nomor: profil.nomor.as_str(),
                usaha_id: usaha_id,
                api_key: input.api_key.as_str(),
                webhook_secret: secret.as_str(),
                cakupan: cakupan_json.as_str(),
                daftar_nomor: Some(daftar_json.clone()),
                dibuat_pada: laravel::now(),
            })
            .await
        }
    }
    .await;

    if let Ok(k) = &hasil {
        let _ = Nomor::sinkron_koneksi(k).await;
    }
    match hasil {
        Ok(k) => {
            crate::audit::catat(&akses, "kirim.koneksi_simpan", k.usaha_id, Some(("koneksi_kirim", k.id)), None).await;
            (StatusCode::CREATED, balasan::ok(ringkasan(&k))).into_response()
        }
        Err(_) => balasan::galat(500, "Koneksi Kirim tidak bisa disimpan"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahKirim {
    /// Rahasia webhook dari dashboard Kirim (Developer → Webhook, tampil
    /// sekali). Dipakai memverifikasi `X-Kirim-Signature`.
    #[validate(required)]
    pub webhook_secret: String,
}

pub async fn update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahKirim>) -> Response {
    let akses = akses_login!(auth);
    let rahasia = input.webhook_secret.trim();
    if rahasia.is_empty() {
        return balasan::galat(422, "Rahasia webhook wajib diisi");
    }
    let mut k = match KoneksiKirim::find(id).await {
        Ok(Some(k)) if akses.boleh_opt(k.usaha_id, PeranTenant::Admin) => k,
        Ok(_) => return balasan::galat(404, "Koneksi Kirim tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Koneksi Kirim tidak bisa dibaca"),
    };
    if update!(k { webhook_secret: rahasia }).await.is_err() {
        return balasan::galat(500, "Rahasia webhook tidak bisa disimpan");
    }
    crate::audit::catat(&akses, "kirim.webhook_rahasia", k.usaha_id, Some(("koneksi_kirim", k.id)), None).await;
    balasan::ok(ringkasan(&k)).into_response()
}

pub async fn index(auth: Auth<User>) -> Response {
    let akses = akses_login!(auth);
    let q = saring_tenant!(KoneksiKirim::query(), KoneksiKirim::usaha_id, &akses);
    match q.get().await {
        Ok(semua) => {
            let daftar: Vec<_> = semua.iter().map(ringkasan).collect();
            balasan::ok(daftar).into_response()
        }
        Err(_) => balasan::galat(500, "Koneksi Kirim tidak bisa dibaca"),
    }
}

pub async fn destroy(auth: Auth<User>, Params(id): Params<u64>) -> Response {
    let akses = akses_login!(auth);
    let k = match KoneksiKirim::find(id).await {
        Ok(Some(k)) if akses.boleh_opt(k.usaha_id, PeranTenant::Admin) => k,
        Ok(_) => return balasan::galat(404, "Koneksi Kirim tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Koneksi Kirim tidak bisa dibaca"),
    };
    // Tangkap id nomor dulu: FK null_on_delete menghapus tautannya saat koneksi dihapus.
    let nomor_terkait: Vec<u64> = Nomor::query()
        .filter(Nomor::koneksi_kirim_id.eq(id))
        .get()
        .await
        .map(|semua| semua.iter().map(|n| n.id).collect())
        .unwrap_or_default();
    let usaha_id = k.usaha_id;
    match k.delete().await {
        Ok(_) => {
            for nid in nomor_terkait {
                let _ = Nomor::tandai_terputus(nid).await;
            }
            crate::audit::catat(&akses, "kirim.koneksi_hapus", usaha_id, Some(("koneksi_kirim", id)), None).await;
            StatusCode::NO_CONTENT.into_response()
        }
        Err(_) => balasan::galat(500, "Koneksi Kirim tidak bisa dihapus"),
    }
}
