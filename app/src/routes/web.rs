use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{
    anggota, autoreply, bank, dokumen, fungsi_ai, gateway_internal, grup, jadwal_latihan, kirim, latihan, log_error,
    masuk, mcp, nomor, oauth_mcp, pemakaian, pengaturan, percakapan, persona, platform, provider_ai, publik, report, ringkasan,
    sinonim, sumber_data, tautan, template, token_mcp, usaha, usulan_sumber, webhook_kirim,
};

async fn spa_index() -> Response {
    match tokio::fs::read("public/index.html").await {
        Ok(bytes) => (
            laravel::http::StatusCode::OK,
            [(laravel::http::header::CONTENT_TYPE, "text/html; charset=utf-8")],
            bytes,
        )
            .into_response(),
        Err(_) => crate::http::balasan::galat(404, "Tidak ditemukan"),
    }
}

pub fn routes(route: &mut Router) {
    route.get("/", spa_index);
    route.get("/api/auth/google", masuk::google);
    route.get("/auth/google/callback", masuk::callback);
    route.get("/api/auth/saya", masuk::saya);
    route.post("/api/auth/keluar", masuk::keluar);
    route.get("/masuk/tautan/{nonce}", tautan::buka);
    route.get("/api/pengaturan", pengaturan::index);
    route.get("/api/provider-ai", provider_ai::index);
    route.post("/api/provider-ai", provider_ai::store);
    route.get("/api/provider-ai/{id}", provider_ai::show);
    route.patch("/api/provider-ai/{id}", provider_ai::update);
    route.delete("/api/provider-ai/{id}", provider_ai::destroy);
    route.post("/api/provider-ai/{id}/deteksi-model", provider_ai::deteksi_model);
    route.post("/api/provider-ai/{id}/cek-akun", provider_ai::cek_akun);
    route.post("/api/provider-ai/{id}/refresh-akun", provider_ai::refresh_akun);
    route.post("/api/provider-ai/{id}/tes", provider_ai::tes);
    route.get("/api/provider-ai/{id}/oauth/mulai", provider_ai::oauth_mulai);
    route.post("/api/provider-ai/{id}/oauth/kode", provider_ai::oauth_kode);
    route.post("/api/provider-ai/{id}/oauth/putuskan", provider_ai::oauth_putuskan);
    route.get("/auth/provider/{preset}/callback", provider_ai::oauth_callback);
    route.get("/api/fungsi-ai", fungsi_ai::index);
    route.put("/api/fungsi-ai", fungsi_ai::update);
    route.get("/api/bank", bank::index);
    route.post("/api/bank", bank::store);
    route.patch("/api/bank/{id}", bank::update);
    route.delete("/api/bank/{id}", bank::destroy);
    route.get("/api/sumber-data", sumber_data::index);
    route.post("/api/sumber-data", sumber_data::store);
    route.patch("/api/sumber-data/{id}", sumber_data::update);
    route.delete("/api/sumber-data/{id}", sumber_data::destroy);
    route.get("/api/dokumen", dokumen::index);
    route.post("/api/dokumen", dokumen::store);
    route.get("/api/dokumen/{id}", dokumen::show);
    route.get("/api/dokumen/{id}/potongan", dokumen::potongan);
    route.patch("/api/dokumen/{id}", dokumen::update);
    route.post("/api/dokumen/{id}/ganti-berkas", dokumen::ganti_berkas);
    route.post("/api/dokumen/{id}/proses-ulang", dokumen::proses_ulang);
    route.post("/api/dokumen/{id}/ekstrak-sumber", usulan_sumber::ekstrak_sumber);
    route.delete("/api/dokumen/{id}", dokumen::destroy);
    route.get("/api/usulan-sumber-data", usulan_sumber::index);
    route.patch("/api/usulan-sumber-data/{id}", usulan_sumber::update);
    route.post("/api/usulan-sumber-data/{id}/setujui", usulan_sumber::setujui);
    route.post("/api/usulan-sumber-data/{id}/tolak", usulan_sumber::tolak);
    route.get("/api/fakta-sumber-data", usulan_sumber::fakta_index);
    route.patch("/api/fakta-sumber-data/{id}", usulan_sumber::fakta_update);
    route.delete("/api/fakta-sumber-data/{id}", usulan_sumber::fakta_destroy);
    route.get("/api/sinonim", sinonim::index);
    route.post("/api/sinonim", sinonim::store);
    route.patch("/api/sinonim/{id}", sinonim::update);
    route.delete("/api/sinonim/{id}", sinonim::destroy);
    route.post("/api/sinonim/cari", sinonim::cari);
    route.post("/api/sinonim/varian", sinonim::varian);
    route.post("/api/sinonim/sapu", sinonim::sapu);
    route.get("/api/sinonim/kata", sinonim::kata);
    route.post("/api/sinonim/tambang", sinonim::tambang);
    route.get("/api/sinonim/tak-terjawab", sinonim::tak_terjawab);
    route.post("/api/sinonim/tak-terjawab/{id}/aksi", sinonim::aksi_tak_terjawab);
    route.get("/api/sinonim/usulan", sinonim::usulan);
    route.post("/api/sinonim/usulan/{id}/setujui", sinonim::setujui_usulan);
    route.post("/api/sinonim/usulan/{id}/tolak", sinonim::tolak_usulan);
    route.get("/api/log-autoreply", autoreply::log_index);
    route.get("/api/log-error/ringkasan", log_error::ringkasan);
    route.get("/api/log-error", log_error::index);
    route.get("/api/log-error/{id}", log_error::show);
    route.post("/api/log-error/tandai-dibaca", log_error::tandai_dibaca);
    route.post("/api/log-error/bersihkan", log_error::bersihkan);
    route.delete("/api/log-error/{id}", log_error::destroy);
    route.get("/api/latihan", latihan::index);
    route.post("/api/latihan", latihan::store);
    route.get("/api/latihan/{id}", latihan::show);
    route.post("/api/latihan/{id}/usulan/{usulan_id}/setujui", latihan::setujui);
    route.post("/api/latihan/{id}/usulan/{usulan_id}/tolak", latihan::tolak);
    route.get("/api/jadwal-latihan", jadwal_latihan::index);
    route.post("/api/jadwal-latihan", jadwal_latihan::store);
    route.patch("/api/jadwal-latihan/{id}", jadwal_latihan::update);
    route.delete("/api/jadwal-latihan/{id}", jadwal_latihan::destroy);
    route.get("/api/serah-terima", autoreply::serah_index);
    route.get("/api/grup", grup::index);
    route.post("/api/grup/sinkron", grup::sinkron);
    route.patch("/api/grup/{id}", grup::update);
    route.get("/api/grup/{id}/pesan", grup::pesan);
    route.get("/api/ringkasan", ringkasan::index);
    route.get("/api/report", report::index);
    route.post("/api/report/buat", report::buat);
    route.get("/api/report/{id}", report::show);
    route.post("/api/report/{id}/setujui", report::setujui);
    route.post("/api/report/{id}/tolak", report::tolak);
    route.post("/api/report/{id}/buat-ulang", report::buat_ulang);
    route.patch("/api/pengaturan", pengaturan::update);
    route.get("/api/persona/{usaha_id}", persona::show);
    route.put("/api/persona/{usaha_id}", persona::update);
    route.delete("/api/persona/{usaha_id}", persona::destroy);
    route.post("/api/onboarding/usaha", usaha::onboarding);
    route.get("/api/usaha", usaha::index);
    route.post("/api/usaha", usaha::store);
    route.patch("/api/usaha/{id}", usaha::update);
    route.delete("/api/usaha/{id}", usaha::destroy);
    route.get("/api/usaha/{id}/pemakaian", pemakaian::show);
    route.get("/api/usaha/{id}/ekspor", pemakaian::ekspor);
    route.get("/api/usaha/{id}/audit", pemakaian::audit);
    route.get("/api/usaha/{id}/anggota", anggota::index);
    route.patch("/api/usaha/{id}/anggota/{user_id}", anggota::update);
    route.delete("/api/usaha/{id}/anggota/{user_id}", anggota::destroy);
    route.get("/api/usaha/{id}/undangan", anggota::undangan_index);
    route.post("/api/usaha/{id}/undangan", anggota::undangan_store);
    route.delete("/api/usaha/{id}/undangan/{undangan_id}", anggota::undangan_destroy);
    route.post("/api/undangan/terima", anggota::terima);
    route.get("/api/platform/tenant", platform::index);
    route.patch("/api/platform/tenant/{id}", platform::update);
    route.get("/api/platform/paket", platform::paket);
    route.get("/api/platform/jatuh-tempo", platform::jatuh_tempo);
    route.get("/api/platform/pendaftaran", platform::pendaftaran_show);
    route.put("/api/platform/pendaftaran", platform::pendaftaran_update);
    route.get("/api/platform/audit", pemakaian::audit_platform);
    route.get("/api/platform/pengguna", platform::pengguna_index);
    route.get("/api/platform/funnel", platform::funnel);
    route.get("/api/platform/ringkasan", platform::ringkasan);
    route.get("/api/platform/invoice", platform::invoice_index);
    route.post("/api/platform/invoice", platform::invoice_store);
    route.patch("/api/platform/invoice/{id}", platform::invoice_update);
    route.get("/api/platform/tiket", platform::tiket_index);
    route.patch("/api/platform/tiket/{id}", platform::tiket_update);
    route.patch("/api/platform/paket/{id}", platform::paket_update);
    route.post("/api/platform/tenant/{id}/verifikasi-wa", platform::verifikasi_wa);
    route.post("/api/platform/pengingat/sapu", platform::pengingat_sapu);
    route.get("/api/publik/paket", publik::paket);
    route.get("/api/publik/status", publik::status);
    route.post("/api/publik/bantuan", publik::bantuan_store);
    route.get("/api/saya/status-pendaftaran", publik::status_pendaftaran);
    route.get("/api/saya/notifikasi", publik::notifikasi_index);
    route.post("/api/saya/notifikasi/{id}/baca", publik::notifikasi_baca);
    route.post("/api/usaha/{id}/undangan/{undangan_id}/kirim-ulang", anggota::undangan_kirim_ulang);
    route.post("/api/platform/pengguna/{id}/tangguhkan", platform::tangguhkan_pengguna);
    route.get("/api/template", template::index);
    route.post("/api/template", template::store);
    route.patch("/api/template/{id}", template::update);
    route.delete("/api/template/{id}", template::destroy);
    route.get("/api/percakapan", percakapan::index);
    route.get("/api/percakapan/{id}", percakapan::show);
    route.post("/api/percakapan/{id}/balas", percakapan::balas);
    route.post("/api/percakapan/{id}/balas-template", percakapan::balas_template);
    route.get("/api/nomor", nomor::index);
    route.patch("/api/nomor/{id}", nomor::update);
    route.post("/api/nomor/unofficial", nomor::mulai_unofficial);
    route.get("/api/nomor/unofficial/{nomor}/status", nomor::status_unofficial);
    route.post("/api/nomor/unofficial/{nomor}/kode", nomor::kode_unofficial);
    route.post("/api/nomor/unofficial/{nomor}/putus", nomor::putus_unofficial);
    route.delete("/api/nomor/unofficial/{nomor}", nomor::hapus_unofficial);
    route.post("/api/kirim", kirim::store);
    route.get("/api/kirim", kirim::index);
    route.patch("/api/kirim/{id}", kirim::update);
    route.delete("/api/kirim/{id}", kirim::destroy);
    route.post("/api/mcp/token", token_mcp::store);
    route.get("/api/mcp/token", token_mcp::index);
    route.patch("/api/mcp/token/{id}", token_mcp::terlindungi);
    route.delete("/api/mcp/token/{id}", token_mcp::destroy);
    // OAuth 2.1 untuk MCP: discovery (RFC 9728/8414), registrasi dinamis
    // (RFC 7591), authorize + persetujuan superadmin, token (PKCE S256).
    route.get("/.well-known/oauth-protected-resource", oauth_mcp::penemuan_sumber);
    route.get("/.well-known/oauth-authorization-server", oauth_mcp::penemuan_server);
    route.get("/oauth/authorize", oauth_mcp::otorisasi);
    route.get("/api/oauth/permintaan", oauth_mcp::permintaan);
    route.post("/api/oauth/keputusan", oauth_mcp::keputusan);
    route.get("/api/oauth/klien", oauth_mcp::klien_index);
    route.patch("/api/oauth/klien/{id}", oauth_mcp::klien_terlindungi);
    route.delete("/api/oauth/klien/{id}", oauth_mcp::klien_cabut);
    route.delete("/api/oauth/token/{id}", oauth_mcp::token_cabut);
    route
        .post("/oauth/register", oauth_mcp::daftar)
        .without_middleware::<PreventRequestForgery>();
    route
        .post("/oauth/token", oauth_mcp::token)
        .without_middleware::<PreventRequestForgery>();
    route
        .post("/webhook/kirim", webhook_kirim::tangani)
        .without_middleware::<PreventRequestForgery>();
    route
        .post("/internal/gateway/pesan", gateway_internal::tangani_pesan)
        .without_middleware::<PreventRequestForgery>();
    route
        .post("/internal/gateway/status", gateway_internal::tangani_status)
        .without_middleware::<PreventRequestForgery>();
    route
        .post("/mcp", mcp::tangani)
        .without_middleware::<PreventRequestForgery>();
    // MCP bersifat POST-only; metode lain dijawab 405 + Allow: POST
    // secara eksplisit (bukan halaman SPA dari fallback).
    route.get("/mcp", mcp::metode_salah);

    route
        .fallback(|request: Request| async move {
            let path = request.uri().path().to_owned();
            let berkas = path.rsplit('/').next().unwrap_or("").contains('.');
            if path.starts_with("/api/") || berkas {
                return crate::http::balasan::galat(404, "Tidak ditemukan");
            }
            spa_index().await
        })
        .without_middleware::<PreventRequestForgery>();
}
