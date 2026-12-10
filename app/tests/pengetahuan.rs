use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::{DokumenPengetahuan, GrupSinonim, PertanyaanTakTerjawab, Usaha, User, UsulanSinonim};
use app::pengetahuan;

const ISI_KATALOG: &str = "Katalog Layanan Cuci\n\nBiaya Pengiriman:\n\nBerapa biaya pengiriman untuk kota yang sama? Biaya pengiriman sebesar Rp25.000 per paket untuk pengiriman dalam kota. Ongkos kirim ke luar kota dihitung per kilogram.\n\nGaransi:\n\nGaransi mesin berlaku 12 bulan sejak tanggal pembelian untuk semua unit yang dibeli di toko kami. Garansi tidak mencakup kerusakan akibat air dan benturan keras dari pengguna sendiri.";

async fn usaha_lain() -> Usaha {
    create!(Usaha {
        nama: "Usaha B",
        slug: "usaha-b",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap()
}

async fn unggah(
    app: &Application,
    user: &User,
    usaha_id: u64,
    nama_file: &str,
    isi: &[u8],
) -> laravel::testing::TestResponse {
    app.post("/api/dokumen")
        .acting_as(user)
        .form(json!({ "usaha_id": usaha_id }))
        .attach("berkas", Attachment::from_data(isi.to_vec(), nama_file))
        .await
}

async fn ambil_dokumen(app: &Application, user: &User, id: u64) -> Value {
    let resp = app.get(&format!("/api/dokumen/{id}")).acting_as(user).await;
    resp.assert_ok();
    resp.json()["data"].clone()
}

#[laravel::test]
async fn unggah_cari_sinonim_normalisasi_typo_dan_isolasi(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();
    let b = usaha_lain().await;

    // Unggah katalog ke usaha A → diproses sinkron di test → siap.
    let resp = unggah(&app, &user, a.id, "katalog.txt", ISI_KATALOG.as_bytes()).await;
    resp.assert_created();
    let id = resp.json()["data"]["id"].as_u64().unwrap();
    let dok = ambil_dokumen(&app, &user, id).await;
    assert_eq!(dok["status"], "siap", "{dok}");
    assert!(dok["jumlah_potongan"].as_u64().unwrap() >= 1);

    // Sinonim: "ongkir" menemukan "biaya pengiriman".
    let hasil = pengetahuan::cari(a.id, "berapa ongkir ke kota", 4).await;
    assert!(!hasil.is_empty(), "ongkir harus menemukan potongan biaya pengiriman");
    assert!(hasil.iter().any(|h| h.isi.contains("25.000")), "{hasil:?}");

    // Normalisasi singkatan + imbuhan: "brp ongkirnya kak".
    let hasil = pengetahuan::cari(a.id, "brp ongkirnya kak", 4).await;
    assert!(!hasil.is_empty(), "brp ongkirnya kak harus menemukan potongan");
    assert!(hasil.iter().any(|h| h.isi.contains("25.000")), "{hasil:?}");

    // Typo lapis fuzzy: "pengirimn" dan "garansii".
    let hasil = pengetahuan::cari(a.id, "pengirimn dalam kota berapa", 4).await;
    assert!(!hasil.is_empty(), "pengirimn harus terkoreksi ke pengiriman");
    let hasil = pengetahuan::cari(a.id, "garansii mesin berapa lama", 4).await;
    assert!(!hasil.is_empty(), "garansii harus terkoreksi ke garansi");
    assert!(hasil.iter().any(|h| h.isi.contains("12 bulan")), "{hasil:?}");

    // ISOLASI: usaha B tidak pernah melihat potongan usaha A.
    let hasil = pengetahuan::cari(b.id, "berapa ongkir ke kota", 4).await;
    assert!(hasil.is_empty(), "usaha B tidak boleh mendapat potongan usaha A");

    // Grup sinonim per usaha juga terisolasi.
    app.post("/api/sinonim")
        .acting_as(&user)
        .json(json!({ "usaha_id": a.id, "label": "jemputan", "kata": ["jemputan", "layanan antar jemput"] }))
        .await
        .assert_created();
    let grup_b = pengetahuan::semua_grup(b.id).await;
    assert!(
        !grup_b.iter().any(|g| g.label == "jemputan"),
        "grup usaha A tidak boleh bocor ke usaha B"
    );
}

#[laravel::test]
async fn duplikat_hash_ditolak_dan_pdf_scan_gagal_jujur(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();

    unggah(&app, &user, a.id, "satu.txt", ISI_KATALOG.as_bytes())
        .await
        .assert_created();
    // Isi persis sama (nama berkas berbeda) → 422 duplikat.
    unggah(&app, &user, a.id, "dua.txt", ISI_KATALOG.as_bytes())
        .await
        .assert_status(422);

    // PDF sah tanpa lapisan teks (setara hasil scan) → gagal jujur.
    let pdf_kosong = {
        use lopdf::content::{Content, Operation};
        use lopdf::{Dictionary, Document, Object, Stream};
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let isi = Content {
            operations: vec![Operation::new("q", vec![])],
        };
        let content_id = doc.add_object(Stream::new(Dictionary::new(), isi.encode().unwrap()));
        let mut halaman = Dictionary::new();
        halaman.set("Type", "Page");
        halaman.set("Parent", pages_id);
        halaman.set("Contents", Object::Reference(content_id));
        let page_id = doc.add_object(Object::Dictionary(halaman));
        let mut pages = Dictionary::new();
        pages.set("Type", "Pages");
        pages.set("Kids", vec![Object::Reference(page_id)]);
        pages.set("Count", 1);
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let mut katalog = Dictionary::new();
        katalog.set("Type", "Catalog");
        katalog.set("Pages", Object::Reference(pages_id));
        let katalog_id = doc.add_object(Object::Dictionary(katalog));
        doc.trailer.set("Root", Object::Reference(katalog_id));
        let mut buf: Vec<u8> = Vec::new();
        doc.save_to(&mut buf).unwrap();
        buf
    };
    let resp = unggah(&app, &user, a.id, "scan.pdf", &pdf_kosong).await;
    resp.assert_created();
    let id = resp.json()["data"]["id"].as_u64().unwrap();
    let dok = ambil_dokumen(&app, &user, id).await;
    assert_eq!(dok["status"], "gagal", "{dok}");
    let alasan = dok["alasan_gagal"].as_str().unwrap_or_default().to_lowercase();
    assert!(alasan.contains("teks"), "alasan harus jujur soal teks: {alasan}");
}

#[laravel::test]
async fn format_docx_md_csv_terproses(app: Application) {
    let _ = &app;
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();

    // DOCX minimal: zip berisi word/document.xml.
    let mut buf: Vec<u8> = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opsi = zip::write::SimpleFileOptions::default();
        zip.start_file("word/document.xml", opsi).unwrap();
        let xml = "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body><w:p><w:r><w:t>Jadwal buka toko kami setiap hari pukul delapan pagi sampai sembilan malam termasuk hari libur nasional kecuali lebaran dua hari pertama.</w:t></w:r></w:p></w:body></w:document>";
        std::io::Write::write_all(&mut zip, xml.as_bytes()).unwrap();
        zip.finish().unwrap();
    }
    let resp = unggah(&app, &user, a.id, "jadwal.docx", &buf).await;
    resp.assert_created();
    let id = resp.json()["data"]["id"].as_u64().unwrap();
    let dok = ambil_dokumen(&app, &user, id).await;
    assert_eq!(dok["status"], "siap", "{dok}");
    let hasil = pengetahuan::cari(a.id, "jadwal buka toko jam berapa", 4).await;
    assert!(hasil.iter().any(|h| h.isi.contains("delapan pagi")), "{hasil:?}");

    // Markdown + CSV lewat jalur teks.
    let md = "# Harga\n\nDaftar harga sewa motor harian mulai Rp75.000 untuk matic dan Rp100.000 untuk motor sport termasuk helm dan jas hujan untuk setiap penyewa.";
    let resp = unggah(&app, &user, a.id, "harga.md", md.as_bytes()).await;
    resp.assert_created();
    let id = resp.json()["data"]["id"].as_u64().unwrap();
    assert_eq!(ambil_dokumen(&app, &user, id).await["status"], "siap");

    let csv = "layanan,durasi,harga\ncuci mobil reguler,45 menit,50000\ncuci mobil premium,90 menit,90000\nsalon interior lengkap,240 menit,350000 untuk semua ukuran mobil keluarga";
    let resp = unggah(&app, &user, a.id, "harga.csv", csv.as_bytes()).await;
    resp.assert_created();
    let id = resp.json()["data"]["id"].as_u64().unwrap();
    assert_eq!(ambil_dokumen(&app, &user, id).await["status"], "siap");
}

#[laravel::test]
async fn crud_sinonim_hapus_vs_nonaktif_dan_global_terkunci(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();

    let resp = app
        .post("/api/sinonim")
        .acting_as(&user)
        .json(json!({ "usaha_id": a.id, "label": "sewa", "kata": ["sewa", "rental"] }))
        .await;
    resp.assert_created();
    let gid = resp.json()["data"]["id"].as_u64().unwrap();

    // Nonaktif via PATCH: baris TETAP ada, aktif=false.
    app.patch(&format!("/api/sinonim/{gid}"))
        .acting_as(&user)
        .json(json!({ "aktif": false }))
        .await
        .assert_ok()
        .assert_json_path("data.aktif", false);
    assert!(
        GrupSinonim::find(gid).await.unwrap().is_some(),
        "nonaktif tidak boleh menghapus baris"
    );

    // Hapus via DELETE: baris hilang permanen.
    app.delete(&format!("/api/sinonim/{gid}"))
        .acting_as(&user)
        .await
        .assert_status(204);
    assert!(GrupSinonim::find(gid).await.unwrap().is_none(), "hapus harus permanen");
    app.patch(&format!("/api/sinonim/{gid}"))
        .acting_as(&user)
        .json(json!({ "aktif": true }))
        .await
        .assert_status(404);

    // Kamus dasar global: tampil di daftar, terkunci dari ubah/hapus.
    let resp = app
        .get(&format!("/api/sinonim?usaha_id={}", a.id))
        .acting_as(&user)
        .await;
    resp.assert_ok();
    let items = resp.json()["data"]["items"].as_array().unwrap().clone();
    let global = items
        .iter()
        .find(|g| g["usaha_id"].is_null())
        .expect("kamus dasar harus tampil")
        .clone();
    let gid_global = global["id"].as_u64().unwrap();
    app.patch(&format!("/api/sinonim/{gid_global}"))
        .acting_as(&user)
        .json(json!({ "aktif": false }))
        .await
        .assert_status(403);
    app.delete(&format!("/api/sinonim/{gid_global}"))
        .acting_as(&user)
        .await
        .assert_status(403);
}

#[laravel::test]
async fn dokumen_nonaktif_lalu_hapus(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();
    let resp = unggah(&app, &user, a.id, "katalog.txt", ISI_KATALOG.as_bytes()).await;
    resp.assert_created();
    let id = resp.json()["data"]["id"].as_u64().unwrap();
    assert!(!pengetahuan::cari(a.id, "berapa ongkir ke kota", 4).await.is_empty());

    // Nonaktif: dokumen hilang dari pencarian, baris tetap ada.
    app.patch(&format!("/api/dokumen/{id}"))
        .acting_as(&user)
        .json(json!({ "aktif": false }))
        .await
        .assert_ok()
        .assert_json_path("data.aktif", false);
    assert!(DokumenPengetahuan::find(id).await.unwrap().is_some());
    assert!(
        pengetahuan::cari(a.id, "berapa ongkir ke kota", 4).await.is_empty(),
        "dokumen nonaktif tidak boleh muncul di pencarian"
    );

    // Hapus permanen: baris + potongan hilang, GET 404.
    app.delete(&format!("/api/dokumen/{id}"))
        .acting_as(&user)
        .await
        .assert_status(204);
    assert!(DokumenPengetahuan::find(id).await.unwrap().is_none());
    app.get(&format!("/api/dokumen/{id}"))
        .acting_as(&user)
        .await
        .assert_status(404);
}

#[laravel::test]
async fn tak_terjawab_teragregasi_dan_aksi_petakan(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();

    // Tanpa bank/dokumen/AI → Gagal, dan pertanyaan tercatat (agregasi 2×).
    for _ in 0..2 {
        let k = app::autoreply::putuskan_jawaban(a.id, "apakah bisa sewa bulanan", &[], "latihan").await;
        assert!(matches!(k.sumber, app::autoreply::SumberJawaban::Gagal));
    }
    let baris = PertanyaanTakTerjawab::query()
        .filter(PertanyaanTakTerjawab::usaha_id.eq(a.id))
        .get()
        .await
        .unwrap();
    assert_eq!(baris.len(), 1, "pertanyaan sama harus teragregasi");
    assert_eq!(baris[0].jumlah_kejadian, 2);
    assert_eq!(baris[0].sumber, "latihan");

    // Aksi jadikan bank: entri bank lahir + status berubah.
    let resp = app
        .post(&format!("/api/sinonim/tak-terjawab/{}/aksi", baris[0].id))
        .acting_as(&user)
        .json(json!({ "aksi": "bank", "jawaban": "Bisa, sewa bulanan mulai Rp1.500.000." }))
        .await;
    resp.assert_ok().assert_json_path("data.status", "sudah_dipetakan");
    let bank = app::models::BankJawaban::query()
        .filter(app::models::BankJawaban::usaha_id.eq(a.id))
        .get()
        .await
        .unwrap();
    assert_eq!(bank.len(), 1);
}

#[laravel::test]
async fn usulan_sinonim_setujui_dan_tolak(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();
    let u1 = create!(UsulanSinonim {
        usaha_id: a.id,
        label: "member",
        kata: "[\"member\",\"anggota\",\"pelanggan setia\"]",
        sumber: "ai_sapu",
        status: "menunggu",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let u2 = create!(UsulanSinonim {
        usaha_id: a.id,
        label: "sampah",
        kata: "[\"sampah\",\"kotoran\"]",
        sumber: "juri",
        status: "menunggu",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();

    app.post(&format!("/api/sinonim/usulan/{}/setujui", u1.id))
        .acting_as(&user)
        .await
        .assert_created();
    let grup = GrupSinonim::query()
        .filter(GrupSinonim::usaha_id.eq(a.id))
        .get()
        .await
        .unwrap();
    assert_eq!(grup.len(), 1);
    assert_eq!(grup[0].sumber, "usulan_ai");
    assert_eq!(grup[0].daftar_kata().len(), 3);

    app.post(&format!("/api/sinonim/usulan/{}/tolak", u2.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.status", "ditolak");
    // Keputusan kedua atas usulan yang sama ditolak.
    app.post(&format!("/api/sinonim/usulan/{}/tolak", u2.id))
        .acting_as(&user)
        .await
        .assert_status(422);
}

#[laravel::test]
async fn mcp_tool_pengetahuan(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();
    let resp = app
        .post("/api/mcp/token")
        .acting_as(&user)
        .json(json!({ "nama": "uji-pengetahuan", "cakupan": "baca+ubah" }))
        .await;
    resp.assert_created();
    let token = resp.json()["data"]["token"].as_str().unwrap().to_owned();
    let panggil = |nama: &str, arg: Value| {
        app.post("/mcp")
            .header("authorization", &format!("Bearer {token}"))
            .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": nama, "arguments": arg } }))
    };

    // tambah_dokumen tanpa alasan → error (alasan wajib untuk tool ubah).
    let r = panggil(
        "tambah_dokumen",
        json!({ "usaha_id": a.id, "nama": "Katalog", "isi": "teks" }),
    )
    .await;
    r.assert_ok();
    let body = r.json();
    let pesan = body["error"]["message"].as_str().unwrap_or_default().to_owned();
    assert!(pesan.contains("alasan"), "{body}");

    // Dengan alasan → dokumen terproses siap.
    let r = panggil(
        "tambah_dokumen",
        json!({
            "usaha_id": a.id, "nama": "Katalog MCP",
            "isi": "Biaya pengiriman dalam kota sebesar Rp25.000 per paket dan biaya pengiriman luar kota dihitung berdasarkan berat serta jarak tempuh pengiriman paket tersebut.",
            "alasan": "uji MCP pengetahuan"
        }),
    )
    .await;
    r.assert_ok();
    let teks = r.json()["result"]["content"][0]["text"].as_str().unwrap().to_owned();
    assert!(teks.contains("\"status\": \"siap\"") || teks.contains("siap"), "{teks}");

    // pengetahuan_cari memakai sinonim dasar.
    let r = panggil(
        "pengetahuan_cari",
        json!({ "usaha_id": a.id, "kueri": "berapa ongkir" }),
    )
    .await;
    r.assert_ok();
    let teks = r.json()["result"]["content"][0]["text"].as_str().unwrap().to_owned();
    assert!(teks.contains("25.000"), "{teks}");

    // sinonim_daftar memuat kamus dasar.
    let r = panggil("sinonim_daftar", json!({})).await;
    r.assert_ok();
    let teks = r.json()["result"]["content"][0]["text"].as_str().unwrap().to_owned();
    assert!(teks.contains("ongkir"), "{teks}");
}

/// Regresi: PDF font Type0 + ToUnicode (blok bfrange kosong, bfchar,
/// bfrange bentuk array, teks heksadesimal Tj/TJ) — pola PDF laporan
/// Google Forms yang dulu ditandai gagal "tidak bisa dibaca teksnya"
/// karena parser CMap lopdf menyerah pada blok kosong itu.
#[laravel::test]
async fn pdf_type0_tounicode_siap(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();
    let pdf = app::pengetahuan::ekstrak::fixture_pdf_type0();
    let resp = unggah(&app, &user, a.id, "laporan-forms.pdf", &pdf).await;
    resp.assert_created();
    let id = resp.json()["data"]["id"].as_u64().unwrap();
    let dok = ambil_dokumen(&app, &user, id).await;
    assert_eq!(dok["status"], "siap", "{dok}");
    assert!(dok["jumlah_potongan"].as_u64().unwrap_or(0) > 0, "{dok}");
    let r = app.get(&format!("/api/dokumen/{id}/potongan")).acting_as(&user).await;
    r.assert_ok();
    let gabungan = r.json().to_string();
    assert!(gabungan.contains("HALO DUNIA"), "{gabungan}");
}

/// Proses ulang: dokumen gagal bisa diproses ulang dari berkas
/// tersimpan (endpoint khusus) tanpa unggah ulang.
#[laravel::test]
async fn proses_ulang_dokumen_gagal(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();

    // PDF tanpa lapisan teks → gagal.
    let pdf_kosong = {
        use lopdf::content::{Content, Operation};
        use lopdf::{Dictionary, Document, Object, Stream};
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let isi = Content {
            operations: vec![Operation::new("q", vec![])],
        };
        let content_id = doc.add_object(Stream::new(Dictionary::new(), isi.encode().unwrap()));
        let mut halaman = Dictionary::new();
        halaman.set("Type", "Page");
        halaman.set("Parent", pages_id);
        halaman.set("Contents", Object::Reference(content_id));
        let page_id = doc.add_object(Object::Dictionary(halaman));
        let mut pages = Dictionary::new();
        pages.set("Type", "Pages");
        pages.set("Kids", vec![Object::Reference(page_id)]);
        pages.set("Count", 1);
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let mut katalog = Dictionary::new();
        katalog.set("Type", "Catalog");
        katalog.set("Pages", Object::Reference(pages_id));
        let katalog_id = doc.add_object(Object::Dictionary(katalog));
        doc.trailer.set("Root", Object::Reference(katalog_id));
        let mut buf: Vec<u8> = Vec::new();
        doc.save_to(&mut buf).unwrap();
        buf
    };
    let resp = unggah(&app, &user, a.id, "scan2.pdf", &pdf_kosong).await;
    resp.assert_created();
    let id = resp.json()["data"]["id"].as_u64().unwrap();
    let dok = ambil_dokumen(&app, &user, id).await;
    assert_eq!(dok["status"], "gagal", "{dok}");

    // Proses ulang: job berjalan lagi dari berkas tersimpan (tetap gagal
    // jujur untuk PDF pindai, dengan alasan yang menyebut operator teks).
    let r = app
        .post(&format!("/api/dokumen/{id}/proses-ulang"))
        .acting_as(&user)
        .await;
    r.assert_ok();
    let dok = ambil_dokumen(&app, &user, id).await;
    assert_eq!(dok["status"], "gagal", "{dok}");
    let alasan = dok["alasan_gagal"].as_str().unwrap_or_default();
    assert!(alasan.contains("operator teks"), "alasan: {alasan}");
}

#[laravel::test]
async fn cari_sinonim_ai_kaya_dan_robust(app: Application) {
    use app::models::{FungsiAi, ProviderAi};
    use laravel::http::client;

    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();

    // Provider AI terfake: balasan "cerewet" — prosa + pagar kode +
    // objek berkelompok, 12 kandidat mentah (1 kata asal, 1 duplikat).
    let kunci_uji = ["kunci", "uji"].join("-");
    let p = create!(ProviderAi {
        nama: "Sinonim AI",
        metode_auth: "api_key",
        base_url: Some("https://sinonim.contoh.id/v1"),
        api_key: Some(kunci_uji.as_str()),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    create!(FungsiAi {
        fungsi: "sinonim",
        provider_ai_id: Some(p.id),
        model: Some("model-x"),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let balasan = "Baik, ini kandidat sinonimnya:\n```json\n{\"inti\": [\"biaya pengiriman\", \"ongkos kirim\", \"ongkir\"], \"formal\": [\"tarif pengiriman\", \"biaya distribusi\"], \"chat\": [\"ongkirnya\", \"ongkos kirim\"], \"singkatan\": [\"ongkir\"], \"terkait\": [\"ekspedisi\", \"jasa kurir\"], \"ejaan\": [\"ongkeer\"]}\n```\nSemoga membantu!";
    let _http = client::fake().with(
        "sinonim.contoh.id/v1/chat/completions",
        client::response().json(json!({ "choices": [{ "message": { "content": balasan } }] })),
    );

    let resp = app
        .post("/api/sinonim/cari")
        .acting_as(&user)
        .json(json!({ "usaha_id": a.id, "kata": "ongkir", "pakai_ai": true }))
        .await;
    resp.assert_ok();
    let data = resp.json()["data"].clone();
    assert!(data["catatan_ai"].is_null(), "AI tidak boleh gagal: {data}");
    let semua = data["kandidat"].as_array().unwrap();
    let ai: Vec<&str> = semua
        .iter()
        .filter(|k| k["sumber"] == "ai")
        .map(|k| k["kata"].as_str().unwrap())
        .collect();
    // Parser menghasilkan 10 kandidat unik dari balasan berkelompok;
    // yang sudah ada di kamus dasar (biaya pengiriman, ongkos kirim,
    // tarif pengiriman) ter-dedupe saat penggabungan — tersisa 5 murni
    // AI. Kata asal tidak pernah jadi kandidat.
    assert_eq!(ai.len(), 5, "kandidat AI sesudah gabung: {ai:?}");
    assert!(ai.contains(&"biaya distribusi"));
    assert!(ai.contains(&"ongkirnya"));
    assert!(ai.contains(&"ekspedisi"));
    assert!(ai.contains(&"jasa kurir"));
    assert!(ai.contains(&"ongkeer"));
    assert!(!semua.iter().any(|k| k["kata"] == "ongkir"));
    // Kandidat kamus dasar tetap hadir berlabel sumbernya.
    assert!(
        semua
            .iter()
            .any(|k| k["kata"] == "biaya pengiriman" && k["sumber"] == "dasar"),
        "kandidat dasar harus tetap ada: {semua:?}"
    );
}
