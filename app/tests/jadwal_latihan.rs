use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::latihan::jadwal::proses_jadwal;
use app::models::{JadwalLatihan, LogError, SesiLatihan, Usaha, User};

async fn buat_jadwal(usaha_id: u64, jenis: &str, berikutnya: i64) -> JadwalLatihan {
    create!(JadwalLatihan {
        usaha_id: usaha_id,
        mode: "latihan",
        topik: Some("jadwal uji"),
        jumlah_giliran: 3,
        jenis: jenis,
        interval_jam: if jenis == "interval" { Some(1) } else { None },
        jam_harian: if jenis == "harian" { Some("07:00") } else { None },
        aktif: true,
        berikutnya_jalan_pada: Some(laravel::time::Timestamp::from_second(berikutnya).unwrap()),
    })
    .await
    .unwrap()
}

#[laravel::test]
async fn api_jadwal_crud_dan_validasi(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let u = Usaha::utama().await.unwrap();

    // Interval tanpa interval_jam → 422.
    app.post("/api/jadwal-latihan")
        .acting_as(&user)
        .json(json!({ "usaha_id": u.id, "mode": "latihan", "jenis": "interval" }))
        .await
        .assert_status(422);
    // interval_jam di luar 1–24 → 422.
    app.post("/api/jadwal-latihan")
        .acting_as(&user)
        .json(json!({ "usaha_id": u.id, "mode": "latihan", "jenis": "interval", "interval_jam": 25 }))
        .await
        .assert_status(422);
    // Harian dengan jam tak sah → 422.
    app.post("/api/jadwal-latihan")
        .acting_as(&user)
        .json(json!({ "usaha_id": u.id, "mode": "latihan", "jenis": "harian", "jam_harian": "24:00" }))
        .await
        .assert_status(422);
    // jumlah_giliran di luar batas sesi → 422.
    app.post("/api/jadwal-latihan")
        .acting_as(&user)
        .json(json!({ "usaha_id": u.id, "mode": "latihan", "jenis": "interval", "interval_jam": 6, "jumlah_giliran": 11 }))
        .await
        .assert_status(422);

    // Buat yang sah → 201 + berikutnya terisi.
    let resp = app
        .post("/api/jadwal-latihan")
        .acting_as(&user)
        .json(json!({ "usaha_id": u.id, "mode": "ujian", "jenis": "interval", "interval_jam": 6, "topik": "cek harga", "jumlah_giliran": 4 }))
        .await;
    resp.assert_created();
    let data = resp.json()["data"].clone();
    let id = data["id"].as_u64().unwrap();
    assert_eq!(data["mode"], "ujian");
    assert_eq!(data["interval_jam"], 6);
    assert!(data["berikutnya_jalan_pada"].as_i64().unwrap() > laravel::now().timestamp().as_second());

    // Daftar tersaring per usaha.
    let daftar = app
        .get(&format!("/api/jadwal-latihan?usaha_id={}", u.id))
        .acting_as(&user)
        .await;
    daftar.assert_ok();
    assert_eq!(daftar.json()["data"]["total"], 1);

    // PATCH pola + toggle aktif; berikutnya dihitung ulang saat diaktifkan.
    let resp = app
        .patch(&format!("/api/jadwal-latihan/{id}"))
        .acting_as(&user)
        .json(json!({ "jenis": "harian", "jam_harian": "07:30", "aktif": false }))
        .await;
    resp.assert_ok();
    assert_eq!(resp.json()["data"]["jenis"], "harian");
    assert_eq!(resp.json()["data"]["jam_harian"], "07:30");
    assert_eq!(resp.json()["data"]["aktif"], false);
    let resp = app
        .patch(&format!("/api/jadwal-latihan/{id}"))
        .acting_as(&user)
        .json(json!({ "aktif": true }))
        .await;
    resp.assert_ok();
    assert!(resp.json()["data"]["berikutnya_jalan_pada"].as_i64().is_some());

    // PATCH tak sah → 422.
    app.patch(&format!("/api/jadwal-latihan/{id}"))
        .acting_as(&user)
        .json(json!({ "jenis": "interval", "interval_jam": 0 }))
        .await
        .assert_status(422);

    // DELETE permanen.
    app.delete(&format!("/api/jadwal-latihan/{id}"))
        .acting_as(&user)
        .await
        .assert_no_content();
    assert!(JadwalLatihan::find(id).await.unwrap().is_none());
    app.get(&format!("/api/jadwal-latihan?usaha_id={}", u.id))
        .acting_as(&user)
        .await
        .assert_ok();
}

#[laravel::test]
async fn api_jadwal_butuh_login(app: Application) {
    app.get("/api/jadwal-latihan").await.assert_status(401);
    app.post("/api/jadwal-latihan")
        .json(json!({ "usaha_id": 1, "mode": "latihan", "jenis": "interval", "interval_jam": 1 }))
        .await
        .assert_status(401);
}

#[laravel::test]
async fn scheduler_membuat_sesi_saat_jatuh_tempo(app: Application) {
    let u = Usaha::utama().await.unwrap();
    let sekarang = laravel::now().timestamp().as_second();
    let j = buat_jadwal(u.id, "interval", sekarang - 60).await;

    let dibuat = proses_jadwal(sekarang).await;
    assert_eq!(dibuat, 1);

    let sesi = SesiLatihan::query()
        .filter(SesiLatihan::jadwal_id.eq(j.id))
        .first()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(sesi.usaha_id, u.id);
    assert_eq!(sesi.jumlah_giliran, 3);
    assert_eq!(sesi.topik.as_deref(), Some("jadwal uji"));

    // Jadwal maju: terakhir tercatat, berikutnya = sekarang + 1 jam.
    let j2 = JadwalLatihan::find(j.id).await.unwrap().unwrap();
    assert_eq!(j2.terakhir_jalan_pada.unwrap().as_second(), sekarang);
    assert_eq!(j2.berikutnya_jalan_pada.unwrap().as_second(), sekarang + 3600);

    // Belum tempo lagi → tidak membuat sesi baru.
    assert_eq!(proses_jadwal(sekarang).await, 0);
}

#[laravel::test]
async fn scheduler_melewati_bila_sesi_masih_berjalan(app: Application) {
    let u = Usaha::utama().await.unwrap();
    let sekarang = laravel::now().timestamp().as_second();
    let j = buat_jadwal(u.id, "interval", sekarang - 60).await;
    create!(SesiLatihan {
        usaha_id: u.id,
        mode: "latihan",
        status: "berjalan",
        jumlah_giliran: 3,
        jadwal_id: Some(j.id),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();

    assert_eq!(proses_jadwal(sekarang).await, 0);
    // Hanya sesi manual di atas; tidak ada sesi baru.
    let jumlah = SesiLatihan::query()
        .filter(SesiLatihan::jadwal_id.eq(j.id))
        .count()
        .await
        .unwrap();
    assert_eq!(jumlah, 1);
    // Berikutnya digeser ke slot berikut (+1 jam dari sekarang).
    let j2 = JadwalLatihan::find(j.id).await.unwrap().unwrap();
    assert_eq!(j2.berikutnya_jalan_pada.unwrap().as_second(), sekarang + 3600);
    // Peringatan tercatat di log error sumber latihan.
    let log = LogError::query()
        .filter(LogError::sumber.eq("latihan".to_owned()))
        .get()
        .await
        .unwrap();
    assert!(log.iter().any(|l| l.pesan.contains("dilewati")));
}

#[laravel::test]
async fn scheduler_mengabaikan_jadwal_nonaktif(app: Application) {
    let u = Usaha::utama().await.unwrap();
    let sekarang = laravel::now().timestamp().as_second();
    let mut j = buat_jadwal(u.id, "interval", sekarang - 60).await;
    laravel::model::update!(j { aktif: false }).await.unwrap();
    assert_eq!(proses_jadwal(sekarang).await, 0);
}

#[laravel::test]
async fn scheduler_harian_jatuh_tempo(app: Application) {
    let u = Usaha::utama().await.unwrap();
    // 2025-12-12 00:30 UTC = 07:30 WIB; jam harian 07:00 sudah lewat 30 menit.
    let sekarang: i64 = 1_765_499_400;
    let j = buat_jadwal(u.id, "harian", sekarang - 1800).await;
    assert_eq!(proses_jadwal(sekarang).await, 1);
    // Berikutnya: besok 07:00 WIB = sekarang + 23,5 jam.
    let j2 = JadwalLatihan::find(j.id).await.unwrap().unwrap();
    assert_eq!(
        j2.berikutnya_jalan_pada.unwrap().as_second(),
        sekarang + 23 * 3600 + 30 * 60
    );
}

#[laravel::test]
async fn scheduler_menghitung_kegagalan_beruntun(app: Application) {
    let u = Usaha::utama().await.unwrap();
    let sekarang = laravel::now().timestamp().as_second();
    let j = buat_jadwal(u.id, "interval", sekarang - 60).await;

    // Tiga sesi selesai-gagal berturut-turut (tanpa balasan CS sama sekali).
    for _ in 0..3 {
        create!(SesiLatihan {
            usaha_id: u.id,
            mode: "latihan",
            status: "selesai",
            ringkasan_juri: Some("AI siswa gagal: Provider AI membalas status 410"),
            jumlah_giliran: 3,
            jadwal_id: Some(j.id),
            dibuat_pada: laravel::now(),
        })
        .await
        .unwrap();
        // Setiap tik mengevaluasi sesi terakhir lalu membuat sesi baru;
        // tutup sesi baru itu sebagai gagal juga untuk putaran berikutnya.
        proses_jadwal(sekarang).await;
        let mut sesi_baru = SesiLatihan::query()
            .filter(SesiLatihan::jadwal_id.eq(j.id))
            .order_by(SesiLatihan::id.desc())
            .first()
            .await
            .unwrap()
            .unwrap();
        if sesi_baru.status == "berjalan" {
            laravel::model::update!(sesi_baru {
                status: "selesai",
                ringkasan_juri: Some("AI siswa gagal: Provider AI membalas status 410"),
            })
            .await
            .unwrap();
        }
        // Geser jadwal agar jatuh tempo lagi pada tik yang sama.
        let mut jj = JadwalLatihan::find(j.id).await.unwrap().unwrap();
        laravel::model::update!(jj {
            berikutnya_jalan_pada: Some(laravel::time::Timestamp::from_second(sekarang - 60).unwrap()),
        })
        .await
        .unwrap();
    }
    // Tik terakhir mengevaluasi kegagalan ketiga → peringatan streak.
    proses_jadwal(sekarang).await;
    let j2 = JadwalLatihan::find(j.id).await.unwrap().unwrap();
    assert!(j2.kegagalan_beruntun >= 3, "beruntun: {}", j2.kegagalan_beruntun);
    let log = LogError::query()
        .filter(LogError::sumber.eq("latihan".to_owned()))
        .get()
        .await
        .unwrap();
    assert!(
        log.iter().any(|l| l.pesan.contains("gagal 3 kali beruntun")),
        "log: {:?}",
        log.iter().map(|l| &l.pesan).collect::<Vec<_>>()
    );
}

async fn buat_token(app: &Application, user: &User, cakupan: &str) -> String {
    let response = app
        .post("/api/mcp/token")
        .acting_as(user)
        .json(json!({ "nama": "uji-jadwal", "cakupan": cakupan }))
        .await;
    response.assert_created();
    response.json()["data"]["token"].as_str().unwrap().to_owned()
}

async fn panggil_mcp(app: &Application, token: &str, nama: &str, arg: Value) -> Value {
    let resp = app
        .post("/mcp")
        .header("authorization", &format!("Bearer {token}"))
        .json(
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": nama, "arguments": arg } }),
        )
        .await;
    resp.assert_ok();
    resp.json()
}

fn hasil_mcp(body: &Value) -> Value {
    assert!(body["result"].is_object(), "tool harus sukses: {body}");
    let teks = body["result"]["content"][0]["text"].as_str().unwrap();
    serde_json::from_str(teks).unwrap()
}

#[laravel::test]
async fn mcp_jadwal_crud(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user, "baca+ubah").await;
    let u = Usaha::utama().await.unwrap();

    // Tambah tanpa alasan → ditolak handler MCP.
    let r = panggil_mcp(
        &app,
        &token,
        "jadwal_latihan_tambah",
        json!({ "usaha_id": u.id, "jenis": "interval", "interval_jam": 6 }),
    )
    .await;
    assert!(r["error"].is_object(), "tanpa alasan harus galat: {r}");

    // Tambah sah.
    let r = hasil_mcp(
        &panggil_mcp(
            &app,
            &token,
            "jadwal_latihan_tambah",
            json!({ "usaha_id": u.id, "jenis": "interval", "interval_jam": 6, "mode": "latihan", "alasan": "uji jadwal mcp" }),
        )
        .await,
    );
    let id = r["id"].as_u64().unwrap();
    assert_eq!(r["interval_jam"], 6);
    assert!(r["berikutnya_jalan_pada"].as_i64().is_some());

    // Validasi: interval_jam 99 → galat tool.
    let r = panggil_mcp(
        &app,
        &token,
        "jadwal_latihan_tambah",
        json!({ "usaha_id": u.id, "jenis": "interval", "interval_jam": 99, "alasan": "uji jadwal mcp" }),
    )
    .await;
    assert!(
        r["result"]["isError"].as_bool().unwrap_or(false) || r["error"].is_object(),
        "harus galat: {r}"
    );

    // Daftar memuat jadwal itu.
    let r = hasil_mcp(&panggil_mcp(&app, &token, "jadwal_latihan_daftar", json!({ "usaha_id": u.id })).await);
    assert_eq!(r["total"], 1);

    // Ubah → harian 07:00 + nonaktif.
    let r = hasil_mcp(
        &panggil_mcp(
            &app,
            &token,
            "jadwal_latihan_ubah",
            json!({ "jadwal_id": id, "jenis": "harian", "jam_harian": "07:00", "aktif": false, "alasan": "uji jadwal mcp" }),
        )
        .await,
    );
    assert_eq!(r["jenis"], "harian");
    assert_eq!(r["aktif"], false);

    // Hapus (token baca+ubah mencakup tingkat hapus).
    let r = hasil_mcp(
        &panggil_mcp(
            &app,
            &token,
            "jadwal_latihan_hapus",
            json!({ "jadwal_id": id, "alasan": "uji jadwal mcp" }),
        )
        .await,
    );
    assert_eq!(r["terhapus"], true);
    assert!(JadwalLatihan::find(id).await.unwrap().is_none());

    // Token baca tidak boleh menambah.
    let token_baca = buat_token(&app, &user, "baca").await;
    let r = panggil_mcp(
        &app,
        &token_baca,
        "jadwal_latihan_tambah",
        json!({ "usaha_id": u.id, "jenis": "interval", "interval_jam": 6, "alasan": "uji jadwal mcp" }),
    )
    .await;
    assert!(
        r["error"].is_object() || r["result"]["isError"].as_bool().unwrap_or(false),
        "token baca harus ditolak: {r}"
    );
}
