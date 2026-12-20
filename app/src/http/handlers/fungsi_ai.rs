use laravel::auth::Auth;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::balasan;
use crate::http::tenant::{Akses, PeranTenant};
use crate::models::{FUNGSI, FungsiAi, ModeUsaha, Pengaturan, ProviderAi, Usaha, User};
use crate::akses_login;

#[laravel::query]
pub struct ParamFungsi {
    /// Tenant yang dilihat/diubah. Kosong: tenant tunggal pemanggil, atau
    /// bawaan platform bagi superadmin.
    pub usaha_id: Option<u64>,
}

/// Tentukan tenant sasaran dari parameter + hak pemanggil.
/// `Ok(None)` = pemetaan bawaan platform (hanya superadmin platform).
async fn sasaran(akses: &Akses, usaha_id: Option<u64>, minimum: PeranTenant) -> Result<Option<u64>, Response> {
    match usaha_id {
        Some(id) => {
            akses.wajib(id, minimum)?;
            Ok(Some(id))
        }
        // Mode satu usaha: pemilik mengatur pemetaan usaha Utama (baris
        // lama hasil migrasi ada di sana). Mode multi: bawaan platform.
        None if akses.platform => match Pengaturan::ambil().await {
            Ok(s) if s.mode_usaha == ModeUsaha::Satu => match Usaha::utama().await {
                Ok(u) => Ok(Some(u.id)),
                Err(_) => Err(balasan::galat(500, "Usaha Utama tidak bisa dibuat")),
            },
            _ => Ok(None),
        },
        None => match akses.ids(minimum).as_deref() {
            Some([satu]) => Ok(Some(*satu)),
            _ => Err(balasan::galat(422, "usaha_id wajib diisi")),
        },
    }
}

async fn daftar(akses: &Akses, usaha_id: Option<u64>) -> Response {
    let semua: Vec<FungsiAi> = FungsiAi::query()
        .get()
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|f| f.usaha_id == usaha_id)
        .collect();
    let providers: Vec<ProviderAi> = ProviderAi::query()
        .get()
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.boleh_dipakai(usaha_id))
        .collect();
    let items: Vec<_> = FUNGSI
        .iter()
        .map(|f| {
            let baris = semua.iter().find(|b| &b.fungsi == f);
            let prov = baris
                .and_then(|b| b.provider_ai_id)
                .and_then(|pid| providers.iter().find(|p| p.id == pid));
            // Penugasan lama ke provider tanpa transport chat harus
            // NAMPAK sebagai peringatan, bukan ranjau senyap.
            let peringatan = prov
                .filter(|p| !crate::ai::bisa_chat_provider(p))
                .map(|p| {
                    format!(
                        "Provider {} belum bisa chat (transport {} belum terimplementasi) — fungsi ini akan gagal sampai dipindah ke provider yang bisa chat",
                        p.nama,
                        crate::ai::transport_provider(p).nama()
                    )
                });
            json!({
                "fungsi": f,
                "usaha_id": usaha_id,
                "provider_ai_id": prov.map(|p| p.id),
                "model": baris.and_then(|b| b.model.clone()),
                "bisa_chat": prov.map(crate::ai::bisa_chat_provider),
                "peringatan": peringatan,
            })
        })
        .collect();
    let _ = akses;
    balasan::ok(json!({ "items": items, "usaha_id": usaha_id })).into_response()
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamFungsi>) -> Response {
    let akses = akses_login!(auth);
    let usaha_id = match sasaran(&akses, param.usaha_id, PeranTenant::Staf).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    daftar(&akses, usaha_id).await
}

#[laravel::input]
#[validate(anyone)]
pub struct SimpanFungsi {
    #[validate(required)]
    pub fungsi: String,
    pub provider_ai_id: Option<u64>,
    pub model: Option<String>,
    pub usaha_id: Option<u64>,
}

pub async fn update(auth: Auth<User>, Valid(input): Valid<SimpanFungsi>) -> Response {
    let akses = akses_login!(auth);
    let usaha_id = match sasaran(&akses, input.usaha_id, PeranTenant::Admin).await {
        Ok(u) => u,
        Err(r) => return r,
    };
    if !FUNGSI.contains(&input.fungsi.as_str()) {
        return balasan::galat(
            422,
            "fungsi harus salah satu dari: balas, siswa, juri, report, sinonim, ekstrak",
        );
    }
    if let Some(pid) = input.provider_ai_id {
        match ProviderAi::find(pid).await {
            // Provider tenant lain diperlakukan seperti tidak ada.
            Ok(Some(p)) if p.boleh_dipakai(usaha_id) => {
                // Validasi berbasis KAPABILITAS transport (registry
                // enum), bukan daftar provider: preset tanpa transport
                // chat yang terimplementasi ditolak saat simpan.
                if !crate::ai::bisa_chat_provider(&p) {
                    return balasan::galat(
                        422,
                        &format!(
                            "Provider {} belum bisa chat (transport {} belum terimplementasi) — pilih provider yang bisa chat",
                            p.nama,
                            crate::ai::transport_provider(&p).nama()
                        ),
                    );
                }
            }
            Ok(_) => return balasan::galat(422, "Provider AI tidak ditemukan"),
            Err(_) => return balasan::galat(500, "Fungsi AI tidak bisa disimpan"),
        }
    }
    let ada = FungsiAi::query()
        .filter(FungsiAi::fungsi.eq(input.fungsi.as_str()))
        .get()
        .await
        .map(|v| v.into_iter().find(|f| f.usaha_id == usaha_id));
    let hasil = match ada {
        Ok(Some(mut b)) => {
            update!(b {
                provider_ai_id: input.provider_ai_id,
                model: input.model.as_deref().filter(|s| !s.is_empty()),
            })
            .await
        }
        Ok(None) => create!(FungsiAi {
            fungsi: input.fungsi.as_str(),
            usaha_id: usaha_id,
            provider_ai_id: input.provider_ai_id,
            model: input.model.as_deref().filter(|s| !s.is_empty()),
            dibuat_pada: laravel::now(),
        })
        .await
        .map(|_| ()),
        Err(_) => return balasan::galat(500, "Fungsi AI tidak bisa disimpan"),
    };
    match hasil {
        Ok(()) => {
            crate::audit::catat(&akses, "fungsi_ai.ubah", usaha_id, None, Some(json!({ "fungsi": input.fungsi }))).await;
            daftar(&akses, usaha_id).await
        }
        Err(_) => balasan::galat(500, "Fungsi AI tidak bisa disimpan"),
    }
}
