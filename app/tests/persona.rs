use std::sync::{Arc, Mutex};

use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::{FungsiAi, Persona, ProviderAi, SesiLatihan, Usaha, User};

fn chat(teks: &str) -> serde_json::Value {
    serde_json::json!({ "choices": [{ "message": { "role": "assistant", "content": teks } }] })
}

async fn provider(nama: &str, base: &str) -> ProviderAi {
    create!(ProviderAi {
        nama: nama,
        metode_auth: "api_key",
        base_url: Some(base),
        api_key: Some("kunci-uji"),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap()
}

async fn atur_fungsi(fungsi: &str, provider_id: u64) {
    create!(FungsiAi {
        fungsi: fungsi,
        provider_ai_id: Some(provider_id),
        model: Some("model-x"),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
}

/// Fake provider `balas` yang merekam prompt sistem yang diterimanya,
/// supaya komposisi prompt (persona vs bawaan) bisa dibuktikan persis.
fn fake_balas(rekaman: Arc<Mutex<Vec<String>>>) -> client::HttpFake {
    client::fake().with("balas.contoh.id/v1/chat/completions", move |req: &client::Request| {
        let sistem = req.data()["messages"][0]["content"].as_str().unwrap_or("").to_owned();
        rekaman.lock().unwrap().push(sistem);
        client::response().json(chat("Halo Kak, aku Sinta! Ada yang bisa aku bantu?"))
    })
}

async fn buat_persona(usaha_id: u64) -> Persona {
    create!(Persona {
        usaha_id: usaha_id,
        nama: "Sinta",
        karakter: "ceria, hangat, dan selalu memperkenalkan diri di balasan pertama",
        gaya_bahasa: "santai dan sopan; panggil pelanggan 'Kak'; sebut diri sendiri 'aku'",
        instruksi_wajib: Some("Selalu tawarkan bantuan lanjutan di akhir jawaban."),
        larangan: Some("Jangan pernah menjanjikan diskon.")
    })
    .await
    .unwrap()
}

#[laravel::test]
async fn persona_masuk_prompt_balas_dan_grounding_tetap_ada(app: Application) {
    let _app = &app;
    let u = Usaha::utama().await.unwrap();
    buat_persona(u.id).await;
    let balas = provider("Balas", "https://balas.contoh.id/v1").await;
    atur_fungsi("balas", balas.id).await;
    let rekaman = Arc::new(Mutex::new(Vec::new()));
    let _http = fake_balas(rekaman.clone());

    let konteks = vec![(true, "halo, buka jam berapa?".to_owned())];
    let keputusan = app::autoreply::putuskan_jawaban(u.id, "halo, buka jam berapa?", &konteks, "latihan").await;
    assert_eq!(keputusan.sumber, app::autoreply::SumberJawaban::Ai);

    let terkirim = rekaman.lock().unwrap();
    assert_eq!(terkirim.len(), 1);
    let sistem = &terkirim[0];
    // Suara persona hadir: nama, karakter, gaya, instruksi, larangan.
    assert!(sistem.contains("Nama kamu Sinta"), "prompt: {sistem}");
    assert!(sistem.contains("ceria, hangat"), "prompt: {sistem}");
    assert!(sistem.contains("panggil pelanggan 'Kak'"), "prompt: {sistem}");
    assert!(sistem.contains("Selalu tawarkan bantuan lanjutan"), "prompt: {sistem}");
    assert!(sistem.contains("Jangan pernah menjanjikan diskon"), "prompt: {sistem}");
    // Grounding tetap ada dan posisinya SESUDAH blok persona (menang).
    let pos_persona = sistem.find("Nama kamu Sinta").unwrap();
    let pos_grounding = sistem.find("Aturan dasar menjawab").unwrap();
    assert!(pos_grounding > pos_persona, "prompt: {sistem}");
    assert!(sistem.contains("Bahasa Indonesia"), "prompt: {sistem}");
    assert!(sistem.contains("jangan mengarang fakta"), "prompt: {sistem}");
}

#[laravel::test]
async fn tanpa_persona_prompt_sama_persis_dengan_bawaan(app: Application) {
    let _app = &app;
    let u = Usaha::utama().await.unwrap();
    let balas = provider("Balas", "https://balas.contoh.id/v1").await;
    atur_fungsi("balas", balas.id).await;
    let rekaman = Arc::new(Mutex::new(Vec::new()));
    let _http = fake_balas(rekaman.clone());

    let konteks = vec![(true, "halo".to_owned())];
    app::autoreply::putuskan_jawaban(u.id, "halo", &konteks, "latihan").await;

    let terkirim = rekaman.lock().unwrap();
    assert_eq!(terkirim.len(), 1);
    assert_eq!(
        terkirim[0],
        "Kamu adalah asisten customer service yang ramah dan ringkas. Jawab dalam Bahasa Indonesia, hanya berdasarkan konteks percakapan."
    );
}

#[laravel::test]
async fn api_persona_crud_penuh(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let u = Usaha::utama().await.unwrap();
    let url = format!("/api/persona/{}", u.id);

    // Belum diatur → persona null, bukan galat.
    app.get(&url)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.persona", serde_json::Value::Null);

    // Nama kosong → 422.
    app.put(&url)
        .acting_as(&user)
        .json(serde_json::json!({ "nama": "  ", "karakter": "ceria" }))
        .await
        .assert_status(422);

    // Buat → 201, lalu terbaca.
    app.put(&url)
        .acting_as(&user)
        .json(serde_json::json!({
            "nama": "Sinta", "karakter": "ceria", "gaya_bahasa": "santai",
            "instruksi_wajib": "Selalu sapa dulu.", "larangan": "Jangan janji diskon."
        }))
        .await
        .assert_created()
        .assert_json_path("data.nama", "Sinta")
        .assert_json_path("data.larangan", "Jangan janji diskon.");
    app.get(&url)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.persona.nama", "Sinta");

    // Simpan lagi = timpa baris yang sama (tetap satu persona per usaha).
    app.put(&url)
        .acting_as(&user)
        .json(serde_json::json!({ "nama": "Sinta", "karakter": "ceria dan tegas", "gaya_bahasa": "santai" }))
        .await
        .assert_ok()
        .assert_json_path("data.karakter", "ceria dan tegas");
    assert_eq!(Persona::query().get().await.unwrap().len(), 1);

    // Hapus → 204, kembali null.
    app.delete(&url).acting_as(&user).await.assert_no_content();
    app.get(&url)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.persona", serde_json::Value::Null);
    // Hapus kedua kali → 404.
    app.delete(&url).acting_as(&user).await.assert_status(404);
}

#[laravel::test]
async fn api_persona_wajib_login(app: Application) {
    let u = Usaha::utama().await.unwrap();
    app.get(&format!("/api/persona/{}", u.id)).await.assert_status(401);
    app.put(&format!("/api/persona/{}", u.id))
        .json(serde_json::json!({ "nama": "Sinta" }))
        .await
        .assert_status(401);
}

/// Bukti warisan: sesi LATIHAN memakai inti penjawab yang sama, jadi CS
/// yang dilatih berbicara dengan persona usaha — tanpa kode khusus
/// latihan.
#[laravel::test]
async fn latihan_mewarisi_persona(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let u = Usaha::utama().await.unwrap();
    buat_persona(u.id).await;
    let siswa = provider("Siswa", "https://siswa.contoh.id/v1").await;
    let balas = provider("Balas", "https://balas.contoh.id/v1").await;
    let juri = provider("Juri", "https://juri.contoh.id/v1").await;
    atur_fungsi("siswa", siswa.id).await;
    atur_fungsi("balas", balas.id).await;
    atur_fungsi("juri", juri.id).await;
    let rekaman = Arc::new(Mutex::new(Vec::new()));
    let _http = client::fake()
        .with(
            "siswa.contoh.id/v1/chat/completions",
            client::response().json(chat("halo, buka jam berapa?")),
        )
        .with("balas.contoh.id/v1/chat/completions", {
            let rekaman = rekaman.clone();
            move |req: &client::Request| {
                let sistem = req.data()["messages"][0]["content"].as_str().unwrap_or("").to_owned();
                rekaman.lock().unwrap().push(sistem);
                client::response().json(chat("Halo Kak, aku Sinta! Kami buka jam 08.00–21.00."))
            }
        })
        .with(
            "juri.contoh.id/v1/chat/completions",
            client::response().json(chat(
                r#"{"skor": null, "ringkasan": "CS menjawab dengan persona yang benar.", "usulan": []}"#,
            )),
        );

    app.post("/api/latihan")
        .acting_as(&user)
        .json(serde_json::json!({ "usaha_id": u.id, "mode": "latihan", "jumlah_giliran": 1 }))
        .await
        .assert_created();
    let sesi = SesiLatihan::query()
        .order_by(SesiLatihan::id.desc())
        .first()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(sesi.status, "selesai");

    let terkirim = rekaman.lock().unwrap();
    assert_eq!(terkirim.len(), 1, "CS latihan harus memanggil fungsi balas sekali");
    assert!(terkirim[0].contains("Nama kamu Sinta"), "prompt latihan: {}", terkirim[0]);
    assert!(terkirim[0].contains("Aturan dasar menjawab"), "prompt latihan: {}", terkirim[0]);
}
