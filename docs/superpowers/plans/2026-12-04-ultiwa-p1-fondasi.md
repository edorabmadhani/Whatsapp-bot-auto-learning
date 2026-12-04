# ULTIWA Rencana 1 — Fondasi + spike Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fondasi ULTIWA yang bisa dipasang: binary Laravel Rust dengan login Google untuk satu
superadmin, pintu darurat, Pengaturan, key Kirim terenkripsi, panel ozorapanel, dan `/mcp`. Fondasi
ini jalan di VPS (Docker) dan VM MUSE, dan bertahan saat VM MUSE restart. Hasil spike dicatat di
`docs/SPIKE.md`.

**Architecture:** Satu app Laravel Rust di `app/` dengan SQLite. JSON API untuk panel ada di grup
`web`, supaya sesi dan CSRF ikut. Webhook dan `/mcp` ada di grup `api`, tanpa sesi. ozorapanel di
`panel/` di-build ke `app/public/`, lalu disajikan binary yang sama. Route web fallback mengembalikan
`public/index.html` untuk rute SPA.

**Tech Stack:** Rust ≥1.99, `laravel-rust` 0.2 (fitur `database-sqlite`), ozorapanel (Vite 8,
React 19, TS, Tailwind 4, TanStack Router, pnpm), Docker Compose (VPS), bash (VM MUSE). Untuk MCP:
crate `rmcp`, atau JSON-RPC manual kalau `rmcp` tidak bisa dipasang.

**Spec:** [`docs/PRD.md`](../../PRD.md) · Peta: [`2026-12-04-ultiwa-roadmap.md`](2026-12-04-ultiwa-roadmap.md)

## Global Constraints

- Jangan pernah menjalankan atau menulis `sudo`, `su`, atau `doas`, baik di Mac, server, skrip, maupun dokumentasi.
- Rahasia (API key Kirim, `GOOGLE_CLIENT_SECRET`, `APP_KEY`, token MCP) tidak boleh masuk repo, log, atau output test. `.env` masuk gitignore.
- Rahasia di layar dan di JSON hanya tampil tersamar: `****` + 4 karakter terakhir.
- Email superadmin hanya dari env `ULTIWA_SUPERADMIN_EMAIL`, tidak ditulis di repo.
- Bentuk balasan JSON panel: `{ "success": bool, "data": ..., "message": string|null }`.
- Nilai mode jalur: `cloud`, `baileys`, `campuran`. Nilai mode usaha: `satu`, `multi`.
- Kirim: base `https://api.kirim.ozolab.id/v1`, header `Authorization: Bearer <key>`, timeout 20 detik, tanpa retry otomatis untuk POST.
- Database: SQLite `DATABASE_URL=sqlite://storage/app/ultiwa.sqlite?mode=rwc&journal_mode=wal&synchronous=normal`.
- Teks UI dalam Bahasa Indonesia.
- Port layanan hanya terbuka di `127.0.0.1`.

## Review Focus

1. Login Google dengan email lain, atau email yang belum diverifikasi Google, harus ditolak tanpa membuat user. Test ada di Task 2.
2. Tautan darurat yang dipakai dua kali, atau sudah lewat 10 menit, harus ditolak. Test ada di Task 3.
3. Key Kirim salah (Kirim membalas 401) atau Kirim tidak bisa dijangkau harus menghasilkan pesan jelas, dan key tidak disimpan. Test ada di Task 5.
4. VM MUSE restart atau diganti: semua proses mati, lalu `start-ultiwa.sh` dipanggil dari hook dengan env tanpa proxy. Harapannya stack hidup lagi, tanpa proses ganda, tanpa `egress-proxy.env` tertimpa kosong, dan tanpa log terhapus. Test ada di Task 9 (`uji-lokal.sh` d–e). Rute SPA dan 404 API tetap diuji di Task 6.
5. `/mcp` tanpa token, dengan token yang dicabut, atau dengan cakupan `baca` yang memanggil tool ubah harus ditolak. Test ada di Task 7.

---

### Task 1: Toolchain dan kerangka app

**Files:**
- Create: `app/` (hasil `laravel new`), `.gitignore`, `README.md`
- Modify: `app/Cargo.toml`, `app/src/app.rs`, `app/.env.example`
- Delete: `app/src/http/middleware/handle_inertia_requests.rs`, `app/resources/js/**` (Inertia)
- Test: `app/tests/api.rs`, `app/tests/sehat.rs`

**Interfaces:**
- Produces: `app::configure() -> ApplicationBuilder`, `app::testing::create()`, route `GET /up`.

- [ ] **Step 1: Pasang toolchain di level user, tanpa sudo.**
  Jalankan `rustup` (pasang lewat `curl https://sh.rustup.rs -sSf | sh -s -- -y --no-modify-path`
  kalau belum ada), lalu `rustup toolchain install stable` dan `rustup default stable`. Pasang
  Laravel CLI dengan `curl -fsSL https://laravel.com/install.sh | sh`. Sebelum dijalankan, baca dulu
  isi skrip itu dan pastikan tidak ada `sudo`. Kalau ada, berhenti dan laporkan.
  Cek: `rustc --version` ≥ 1.99, `~/.laravel/bin/laravel --version` keluar tanpa error.
  Rust Homebrew 1.95 terlalu tua, jadi pakai rustup.
- [ ] **Step 2: Buat app.**
  Di folder `ULTIWA`, jalankan `laravel new app --rust`. Di `Cargo.toml`, ganti fitur
  `database-postgres` menjadi `database-sqlite`, buang `redis` dan `sqs`, lalu ganti nama package
  menjadi `ultiwa` (lib tetap `app`). Di `.env.example`, isi `APP_NAME=ULTIWA`, `DATABASE_URL` sesuai
  Global Constraints, `QUEUE_CONNECTION=database`, `SESSION_DRIVER=database`,
  `ULTIWA_SUPERADMIN_EMAIL=`, `GOOGLE_CLIENT_ID=`, `GOOGLE_CLIENT_SECRET=`, dan
  `KIRIM_API_URL=https://api.kirim.ozolab.id/v1`.
- [ ] **Step 3: Buang Inertia.**
  Hapus middleware `HandleInertiaRequests` dari `src/app.rs`, hapus `resources/js`, dan hapus
  dependensi frontend dari `app/package.json`. Panel berasal dari `panel/` (Task 6).
- [ ] **Step 4: Tulis test `app/tests/sehat.rs`.**
  ```rust
  #[laravel::test]
  async fn up_menjawab_ok(app: Application) { app.get("/up").await.assert_ok(); }
  ```
- [ ] **Step 5: Jalankan `cd app && cargo test`.** Harapan: `up_menjawab_ok` dan test bawaan `tests/api.rs` lolos.
- [ ] **Step 6: Siapkan git.**
  Isi `.gitignore` di root: `app/target/`, `app/.env`, `app/storage/app/*.sqlite*`,
  `panel/node_modules/`, `panel/dist/`, `app/public/assets/`, dan `app/public/index.html`.
  `README.md` cukup satu paragraf, berisi tautan ke `docs/PRD.md` dan cara `cargo test`.
- [ ] **Step 7: Commit** `feat: kerangka app Laravel Rust (sqlite, tanpa inertia)`.

### Task 2: Balasan JSON dan login Google superadmin

**Files:**
- Create: `app/src/http/balasan.rs`, `app/src/http/handlers/masuk.rs`, `app/database/migrations/0002_..._kolom_provider_users.rs`
- Modify: `app/src/models/user.rs`, `app/src/routes/web.rs`, `app/src/config/services.rs`
- Test: `app/tests/masuk.rs`

**Interfaces:**
- Produces:
  - `balasan::ok<T: Serialize>(data: T) -> Json<Value>`;
    `balasan::galat(status: u16, pesan: &str) -> Response`, yang selalu membungkus
    `{success,data,message}`.
  - Route `GET /api/auth/google?redirect=<path>` dan `GET /auth/google/callback`.
  - `GET /api/auth/saya` → `{id, nama, email, peran:"superadmin", aktif:true}`, atau 401.
  - `POST /api/auth/keluar` → 204.
  - `masuk::superadmin(email: &str) -> bool`.
  - Middleware grup terlindungi untuk `/api/*` panel: 401 JSON kalau belum login (bukan redirect).

- [ ] **Step 1: Tulis test di `app/tests/masuk.rs`.**
  Semua test memakai `social::fake()` dan env `ULTIWA_SUPERADMIN_EMAIL=pemilik@contoh.id`.
  - `superadmin_bisa_masuk`: profil `verified_email("pemilik@contoh.id")`. Buka `/api/auth/google?redirect=/pengaturan` → `assert_redirect`. Buka `/auth/google/callback` → `assert_redirect_to("/pengaturan")`. Lalu `/api/auth/saya` → `assert_ok`, `assert_json_path("data.email","pemilik@contoh.id")`, dan `assert_json_path("data.peran","superadmin")`.
  - `email_lain_ditolak`: profil `verified_email("orang@lain.id")`. Callback → `assert_redirect_to("/masuk?galat=akses")`. Jumlah user tetap 0.
  - `email_belum_terverifikasi_ditolak`: profil tanpa `verified_email`. Hasilnya sama dengan kasus di atas.
  - `saya_tanpa_login_401`: `/api/auth/saya` → `assert_status(401)` dan `assert_json_path("success", false)`.
  - `redirect_luar_diabaikan`: `?redirect=https://jahat.id` → setelah callback, `assert_redirect_to("/")`.
  - `keluar_menghapus_sesi`: login dengan `acting_as`, lalu `POST /api/auth/keluar` → `assert_no_content`. Setelah itu `/api/auth/saya` → 401.
- [ ] **Step 2: Jalankan `cargo test --test masuk`.** Harapan: FAIL, karena route belum ada.
- [ ] **Step 3: Implementasi.**
  - Migrasi: `users.password` jadi nullable, lalu tambah `provider` dan `provider_id` (nullable,
    unique gabungan).
  - Callback mencari user berdasarkan `provider` + `provider_id`, dan hanya membuat user kalau
    `profile.verified_email()` sama dengan `ULTIWA_SUPERADMIN_EMAIL`. Perbandingannya tanpa beda huruf
    besar-kecil.
  - Nilai `redirect` hanya diterima kalau diawali satu `/`. Nilai itu disimpan di sesi sebelum
    `social::redirect`.
  - Semua route `/api/*` panel didefinisikan di `src/routes/web.rs` (grup `web`).
- [ ] **Step 4: Jalankan `cargo test --test masuk`.** Harapan: PASS.
- [ ] **Step 5: Commit** `feat: login google satu superadmin + balasan json`.

### Task 3: Pintu darurat `masuk:tautan`

**Files:**
- Create: `app/src/console/masuk_tautan.rs`, `app/database/migrations/0003_..._tautan_masuk.rs`, `app/src/models/tautan_masuk.rs`
- Modify: `app/src/routes/web.rs`, `app/src/console/mod.rs`
- Test: `app/tests/tautan_masuk.rs`

**Interfaces:**
- Consumes: `masuk::superadmin`, model `User` (Task 2).
- Produces:
  - Perintah `ultiwa masuk:tautan`, yang mencetak satu URL bertanda tangan dan berlaku 10 menit.
  - Route `GET /masuk/tautan/{nonce}` (signed).
  - Tabel `tautan_masuk(nonce unique, dipakai_pada nullable, kedaluwarsa_pada)`.

- [ ] **Step 1: Tulis test.**
  - `tautan_sekali_pakai`: `app.command("masuk:tautan")` → `assert_successful`, dan output berisi `/masuk/tautan/`. Buka URL itu → `assert_redirect_to("/")`, lalu `/api/auth/saya` → 200. Buka URL yang sama lagi → `assert_status(403)`.
  - `tautan_kedaluwarsa`: majukan waktu 11 menit dengan fasilitas `laravel::time` di test, lalu buka URL → 403.
  - `tanpa_env_superadmin_gagal`: env kosong → perintah keluar dengan error yang memuat `ULTIWA_SUPERADMIN_EMAIL`.
- [ ] **Step 2: Jalankan `cargo test --test tautan_masuk`.** Harapan: FAIL.
- [ ] **Step 3: Implementasi.** Superadmin dibuat kalau belum ada, dengan email dari env.
- [ ] **Step 4: Jalankan test.** Harapan: PASS.
- [ ] **Step 5: Commit** `feat: tautan masuk darurat sekali pakai`.

### Task 4: Pengaturan

**Files:**
- Create: `app/src/models/pengaturan.rs`, `app/src/http/handlers/pengaturan.rs`, `app/database/migrations/0004_..._pengaturan.rs`
- Modify: `app/src/routes/web.rs`
- Test: `app/tests/pengaturan.rs`

**Interfaces:**
- Produces:
  - Tabel `pengaturan(kunci text primary, nilai text)`.
  - `Pengaturan::ambil() -> laravel::Result<SetelanUltiwa>`, dengan
    `struct SetelanUltiwa { mode_jalur: ModeJalur, mode_usaha: ModeUsaha, nomor_pemilik: Option<String> }`.
  - `enum ModeJalur { Cloud, Baileys, Campuran }` dan `enum ModeUsaha { Satu, Multi }` (serde
    lowercase).
  - Nilai bawaan: `campuran` dan `satu`.
  - `GET /api/pengaturan` dan `PATCH /api/pengaturan` (sebagian field boleh dikirim).

- [ ] **Step 1: Tulis test.**
  - `bawaan`: GET → `data.mode_jalur == "campuran"`, `data.mode_usaha == "satu"`, `data.nomor_pemilik == null`.
  - `ubah`: PATCH `{"mode_jalur":"cloud","nomor_pemilik":"6281234567890"}` → GET mengembalikan nilai baru.
  - `nilai_salah_ditolak`: `{"mode_jalur":"sms"}` → `assert_status(422)` dan `success == false`. Nomor `"0812abc"` juga ditolak, karena formatnya harus `^62\d{8,13}$`.
  - `butuh_login`: tanpa `acting_as` → 401.
- [ ] **Step 2: Jalankan `cargo test --test pengaturan`.** Harapan: FAIL.
- [ ] **Step 3: Implementasi.** Pakai `#[laravel::input]` + `Valid<T>`. Galat validasi dibungkus `balasan::galat(422, …)`.
- [ ] **Step 4: Jalankan test.** Harapan: PASS.
- [ ] **Step 5: Commit** `feat: pengaturan mode jalur, mode usaha, nomor pemilik`.

### Task 5: Koneksi Kirim (API key terenkripsi)

**Files:**
- Create: `app/src/kirim/mod.rs` (klien), `app/src/models/koneksi_kirim.rs`, `app/src/http/handlers/kirim.rs`, `app/database/migrations/0005_..._koneksi_kirim.rs`
- Modify: `app/src/routes/web.rs`
- Test: `app/tests/kirim.rs`

**Interfaces:**
- Produces:
  - Tabel `koneksi_kirim(id, nomor text unique, api_key text, webhook_secret text, dibuat_pada)`.
    `api_key` dan `webhook_secret` bertipe `Encrypted<String>`.
  - `KlienKirim::baru(api_key: &str) -> KlienKirim`; `KlienKirim::saya(&self) -> Result<ProfilKirim, GalatKirim>`;
    `struct ProfilKirim { nomor: String, cakupan: Vec<String> }`. Nomor diambil dari
    `data.phone.display_phone_number`, tanpa spasi atau tanda `+`.
  - `enum GalatKirim { KeyDitolak, TakTerjangkau, Lain(String) }`.
  - `POST /api/kirim` `{api_key}` → 201 `{id, nomor, api_key:"****a1b2", cakupan}`.
  - `GET /api/kirim` → daftar dengan key tersamar.
  - `DELETE /api/kirim/{id}` → 204.

- [ ] **Step 1: Tulis test, dengan `client::fake()` pada `api.kirim.ozolab.id/v1/me`.**
  - `key_benar_disimpan`: fake mengembalikan `{"success":true,"data":{"phone":{"display_phone_number":"+62 812-3456-7890"},"scopes":["messages:send"]}}`. POST → `assert_created`, `data.nomor == "6281234567890"`, `data.api_key == "****a1b2"` (key `kir_test_a1b2`). Isi kolom `api_key` mentah di DB ≠ `kir_test_a1b2`. Request ke Kirim membawa header `Authorization: Bearer kir_test_a1b2`.
  - `key_ditolak_tidak_disimpan`: fake 401 → 422, `message` berisi "API key Kirim ditolak", dan tabel kosong.
  - `kirim_mati`: `client::failed_connection()` → 502, `message` berisi "Kirim tidak bisa dihubungi", dan tabel kosong.
  - `nomor_sama_diperbarui`: dua kali POST untuk nomor yang sama → tetap 1 baris, dan key terbaru yang tersimpan.
  - `json_tidak_pernah_bocor`: GET → body tidak memuat `kir_test_a1b2`.
- [ ] **Step 2: Jalankan `cargo test --test kirim`.** Harapan: FAIL.
- [ ] **Step 3: Implementasi.** Pakai klien HTTP Laravel dengan timeout 20 detik. `webhook_secret` dibuat acak (32 byte, hex) saat simpan pertama.
- [ ] **Step 4: Jalankan test.** Harapan: PASS.
- [ ] **Step 5: Commit** `feat: koneksi kirim dengan api key terenkripsi`.

### Task 6: Panel ozorapanel tersaji dari binary

**Files:**
- Create: `panel/` (salinan `github.com/edorabma9304/ozorapanel`, tanpa `.git`), `panel/src/routes/_app/pengaturan/ultiwa.tsx`
- Modify: `panel/src/lib/adapter/rest.ts`, `panel/.env.production`, `panel/vite.config.ts` (`build.outDir = '../app/public'`, `emptyOutDir: false`), `app/src/routes/web.rs` (fallback SPA)
- Test: `app/tests/spa.rs`, test Vitest panel yang ada

**Interfaces:**
- Consumes: `/api/auth/*` (Task 2), `/api/pengaturan` (Task 4), `/api/kirim` (Task 5).
- Produces:
  - Hasil build `app/public/index.html` + `app/public/assets/*`.
  - Web fallback: jalur tanpa titik dan bukan `/api/…` → `public/index.html` (200).
    `/api/…` yang tidak dikenal → 404 JSON.

- [ ] **Step 1: Tulis `app/tests/spa.rs`.** Siapkan `public/index.html` palsu di test fixture.
  - `rute_spa_dapat_index`: `GET /pengaturan` → `assert_ok` dan `assert_see("<div id=\"root\">")`.
  - `api_tak_dikenal_404_json`: `GET /api/tidak-ada` → 404 dan `success == false`.
  - `aset_tidak_ada_404`: `GET /assets/x.js` → 404, bukan index.html.
- [ ] **Step 2: Jalankan `cargo test --test spa`.** Harapan: FAIL.
- [ ] **Step 3: Implementasi fallback di `web.rs`.** Hasilnya: test PASS.
- [ ] **Step 4: Salin dan rapikan panel.**
  - Salin repo, lalu `pnpm install` dan `pnpm demo:strip`.
  - Di `rest.ts`, ganti syarat `APP.apiBaseUrl` wajib menjadi fallback ke `window.location.origin`.
  - Tambahkan header `X-XSRF-TOKEN` yang dibaca dari cookie `XSRF-TOKEN` untuk metode selain GET.
  - Di `.env.production`, isi `VITE_DATA_DRIVER=rest` dan `VITE_APP_NAME="ULTIWA"`.
  - Sembunyikan menu Pengguna/peran. Satu-satunya peran adalah `superadmin`.
  - Dua surel superadmin bawaan template dikosongkan, karena backend yang memutuskan.
- [ ] **Step 5: Buat halaman Pengaturan ULTIWA.** Isinya pilihan mode jalur (3 opsi), mode usaha (2 opsi), dan nomor pemilik. Daftar koneksi Kirim memakai form tambah key (input `type=password`) dan tombol hapus. Bagian Kirim disembunyikan saat mode `baileys`.
- [ ] **Step 6: Verifikasi.** Jalankan `cd panel && pnpm typecheck && pnpm lint && pnpm test && pnpm build`. Harapan: semua lolos, dan `app/public/index.html` ada.
- [ ] **Step 7: Coba lokal.**
  Isi `app/.env` dari `.env.example` dengan client Google pemilik. Callback lokal
  `http://localhost:8000/auth/google/callback` harus didaftarkan pemilik di Google Cloud. Jalankan
  `laravel dev` dan buka `/masuk`. Harapan: login Google masuk ke dasbor, dan Pengaturan tersimpan
  setelah dimuat ulang. Kalau kredensial Google belum ada, pakai `ultiwa masuk:tautan`.
- [ ] **Step 8: Commit** `feat: panel ozorapanel tersaji dari binary`.

### Task 7: MCP server `/mcp` dengan tool `ringkasan`

**Files:**
- Create: `app/src/mcp/mod.rs` (transport + daftar tool), `app/src/mcp/alat/ringkasan.rs`, `app/src/models/token_mcp.rs`, `app/database/migrations/0006_..._token_mcp.rs`, `app/src/http/handlers/token_mcp.rs`
- Modify: `app/src/routes/api.rs`, `app/src/routes/web.rs`, `app/Cargo.toml`
- Test: `app/tests/mcp.rs`

**Interfaces:**
- Consumes: `Pengaturan::ambil()` (Task 4), `KoneksiKirim` (Task 5).
- Produces:
  - Tabel `token_mcp(id, nama, hash text unique, cakupan text check in ('baca','baca+ubah'), terakhir_dipakai_pada, dicabut_pada)`. Yang disimpan hanya SHA-256 token.
  - `POST /api/mcp/token` `{nama, cakupan}` → 201 `{id, token}`. Token utuh (`ultiwa_mcp_` + 40 karakter acak) hanya muncul di balasan ini.
  - `GET /api/mcp/token` → daftar tanpa token. `DELETE /api/mcp/token/{id}` → cabut.
  - `POST /mcp` (grup `api`, `Authorization: Bearer`): JSON-RPC MCP 2025-06-18, Streamable HTTP tanpa sesi.
  - Trait internal: `trait AlatMcp { fn nama() -> &'static str; fn ubah() -> bool; async fn panggil(arg: Value) -> laravel::Result<Value>; }`. Rencana 7 menambah tool lewat trait ini.
  - Tool `ringkasan` (baca): `{mode_jalur, mode_usaha, nomor_official: [<nomor tersamar>], versi}`.

- [ ] **Step 1: Tulis test.**
  - `tanpa_token_401`: POST `/mcp` `initialize` → 401.
  - `initialize_dan_daftar_alat`: token `baca` → `initialize` mengembalikan `result.serverInfo.name == "ultiwa"`, dan `tools/list` memuat `ringkasan`.
  - `panggil_ringkasan`: `tools/call {"name":"ringkasan"}` → `result.content[0].text` memuat `"mode_jalur"`, dan tidak memuat API key Kirim.
  - `token_dicabut_401`: setelah `DELETE /api/mcp/token/{id}`, panggilan → 401.
  - `cakupan_baca_tidak_boleh_ubah`: daftarkan tool palsu `uji_ubah` (khusus test, `ubah()==true`). Token `baca` → error JSON-RPC `-32001` dengan pesan "Token ini hanya boleh membaca".
  - `token_hanya_tampil_sekali`: `GET /api/mcp/token` tidak memuat nilai token.
- [ ] **Step 2: Jalankan `cargo test --test mcp`.** Harapan: FAIL.
- [ ] **Step 3: Coba `rmcp` dulu.**
  Pasang `rmcp` dengan fitur server Streamable HTTP (mode stateless), lalu pasang service Axum-nya ke
  route `/mcp`. Kalau router Laravel Rust tidak menerima service Axum mentah, atau `rmcp` butuh
  sesi, tulis JSON-RPC manual untuk `initialize`, `notifications/initialized` (202), `tools/list`,
  dan `tools/call` di handler biasa. Catat pilihan yang dipakai beserta alasannya untuk Task 9.
- [ ] **Step 4: Jalankan test.** Harapan: PASS.
- [ ] **Step 5: Coba dari Claude Code.**
  Jalankan `claude mcp add --transport http ultiwa-lokal http://localhost:8000/mcp --header "Authorization: Bearer <token>"`,
  lalu panggil `ringkasan`. Harapan: hasilnya tampil. Setelah itu hapus server lokal itu dengan
  `claude mcp remove ultiwa-lokal`.
- [ ] **Step 6: Commit** `feat: mcp server dengan token dan tool ringkasan`.

### Task 8: Paket pasang VPS

**Files:**
- Create: `deploy/Dockerfile`, `deploy/vps/compose.yaml`, `deploy/vps/README.md`, `scripts/build-linux.sh`

**Interfaces:**
- Consumes: binary `ultiwa`, `app/public/`.
- Produces:
  - `scripts/build-linux.sh`: build statis `x86_64-unknown-linux-musl` di dalam container Docker
    (OrbStack), hasilnya `dist/ultiwa-linux-x86_64.tar.gz` (binary + `public/` + `resources/` +
    `storage/` kosong). Tarball yang sama dipakai VPS dan VM MUSE.
  - Image `ultiwa:lokal` (`debian:bookworm-slim` + tarball, user non-root `ultiwa`, workdir `/srv/ultiwa`).
  - Compose dengan layanan `web` (`./ultiwa`, port `127.0.0.1:9010:8000`), `worker`
    (`./ultiwa queue:work`), dan `scheduler` (`./ultiwa schedule:work`; kalau perintah itu tidak
    ada, loop `schedule:run` tiap 60 detik). Semua layanan `restart: unless-stopped`. Volume
    `./data:/srv/ultiwa/storage`, dan `.env` di-mount baca-saja.

- [ ] **Step 1: Build tarball.** Jalankan `scripts/build-linux.sh`. Harapan: `file` atas binary menunjukkan `statically linked`.
- [ ] **Step 2: Build image.** Jalankan `docker compose -f deploy/vps/compose.yaml up -d --build`. Harapan: tiga container `running`.
- [ ] **Step 3: Cek.** `curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:9010/up` → `200`. `curl -s http://127.0.0.1:9010/api/auth/saya` → status 401 dengan `"success":false`. Log `worker` dan `scheduler` tidak menunjukkan panic.
- [ ] **Step 4: Cek pulih setelah restart.** Jalankan `docker compose restart`, lalu `/up` → 200 lagi, dan data Pengaturan yang tadi diisi masih ada.
- [ ] **Step 5: Commit** `feat: build linux statis + paket pasang vps (compose)`.

### Task 9: Paket pasang VM MUSE (tahan restart)

Acuan wajib: `edorabma9304/danwa_muse`, yaitu `DEPLOY.md` (aturan emas + daftar jebakan),
`scripts/start-danwa.sh`, `service-loop.sh`, `danwa-ctl.sh`, `tunnel-loop.sh`,
`tunnel-watchdog.sh`, `mini-dns.py`, `edge-forwarder.py`, dan `automation/danwa-health.sh` +
`AUTOMATION.md`. Skrip-skrip ini sudah terbukti di VM MUSE. Salin dan sesuaikan, jangan menulis
dari nol.

**Files:**
- Create: `deploy/muse/start-ultiwa.sh`, `deploy/muse/service-loop.sh`, `deploy/muse/ultiwa-ctl.sh`, `deploy/muse/tunnel-loop.sh`, `deploy/muse/tunnel-watchdog.sh`, `deploy/muse/mini-dns.py`, `deploy/muse/edge-forwarder.py`, `deploy/muse/ultiwa-health.sh`, `deploy/muse/AUTOMATION.md`, `deploy/muse/README.md` (runbook)
- Test: `deploy/muse/uji-lokal.sh`, yang menjalankan simulasi di container `debian:bookworm-slim`

**Interfaces:**
- Consumes: `dist/ultiwa-linux-x86_64.tar.gz` (Task 8).
- Produces:
  - Layout `~/workspace/ultiwa-deploy/{bin,public,resources,data/{.env,storage,wa-credentials,cloudflared-token.txt},run,logs}`.
    `ULTIWA_DEPLOY` bisa di-override untuk uji lokal.
  - `start-ultiwa.sh`: idempotent, aman dipanggil berkali-kali dan dari hook atau cron dengan env
    minimal. Urutannya:
    1. tulis `data/egress-proxy.env` dari `HTTPS_PROXY` pemanggil, dengan userinfo dibuang; kalau
       env kosong, file lama dipertahankan;
    2. ekspor `SSL_CERT_FILE` / `NODE_EXTRA_CA_CERTS` ke `/run/hatch/egress-tls/ca-bundle.pem` kalau
       file itu ada;
    3. tunnel: kalau 127.0.0.2:53 dan 127.0.0.1:7844 sudah mendengar (milik DANWA), pakai saja;
       kalau belum, jalankan mini-dns dan edge-forwarder sendiri di bawah `tunnel-loop.sh`;
       cloudflared milik ULTIWA memakai `--metrics 127.0.0.1:20242`, `--protocol http2`, dan token
       dari `data/cloudflared-token.txt`;
    4. `tunnel-watchdog.sh` (cek `ha_connections` di :20242);
    5. layanan `web`, `worker`, dan `scheduler` di bawah `service-loop.sh`. Layanan `gateway`
       menyusul di Rencana 3.
  - `ultiwa-ctl.sh status|stop|restart [web|worker|scheduler|cloudflared]`: berbasis flock +
    pidfile di `run/`. Pola `pgrep` ditulis dengan path persis, dan `pkill -f` dilarang.
  - Semua log ditulis append ke `logs/<layanan>.log`, dengan rotasi satu generasi saat lebih dari
    5 MB.
  - `ultiwa-health.sh`: hook runtime MUSE, poll 60 detik. Yang dicek: URL publik (dari `.env`
    `APP_URL`) + `/up` → keadaan `up`/`down`, dengan state di `~/hooks/state/ultiwa-health.state`.
    Hook diam saat sehat. Agen dibangunkan saat transisi ke `down`, lalu tiap 15 menit selama masih
    turun.
  - `AUTOMATION.md`: definisi hook `ultiwa-health` + cron `ultiwa-watchdog` (tiap 20 menit),
    beserta instruksi untuk agen MUSE: jalankan `start-ultiwa.sh`, verifikasi, lalu lapor hanya bila
    ada yang dipulihkan atau masih gagal.

- [ ] **Step 1: Tulis `uji-lokal.sh`.** Skrip ini menjalankan container `debian:bookworm-slim` dengan
  tarball, `ULTIWA_DEPLOY=/tmp/ud`, tanpa token tunnel (cloudflared dilewati dengan peringatan), lalu
  memeriksa:
  - (a) `start-ultiwa.sh` → `ultiwa-ctl.sh status` menunjukkan `web`, `worker`, dan `scheduler`
    hidup, dan `/up` 200;
  - (b) `start-ultiwa.sh` dipanggil lagi → tidak ada proses ganda (jumlah pid per layanan tetap 1);
  - (c) proses `web` dibunuh dengan `kill <pid dari pidfile>` → dalam 10 detik `/up` 200 lagi;
  - (d) simulasi restart VM: bunuh semua proses milik user di container, hapus `run/*.pid`, lalu
    `start-ultiwa.sh` dengan env tanpa `HTTPS_PROXY` → stack hidup lagi, dan `data/egress-proxy.env`
    lama tidak tertimpa kosong;
  - (e) `logs/web.log` tetap memuat baris dari sebelum restart (append).
- [ ] **Step 2: Jalankan `deploy/muse/uji-lokal.sh`.** Harapan: FAIL, karena skrip belum ada.
- [ ] **Step 3: Implementasi.** Salin skrip DANWA lalu sesuaikan nama, path, dan port. Bagian chroot, MariaDB, `php -S`, dan bind mount dibuang.
- [ ] **Step 4: Jalankan `deploy/muse/uji-lokal.sh`.** Harapan: (a)–(e) lolos.
- [ ] **Step 5: Cek skrip.** `grep -rnE '\bsudo\b|\bsu\b|doas|pkill -f|: > .*\.log' deploy scripts` → kosong. `bash -n` lolos untuk semua `.sh`.
- [ ] **Step 6: Tulis runbook `deploy/muse/README.md`.** Isinya:
  - pasang dari nol;
  - membuat tunnel Cloudflare dan hostname;
  - mengisi `.env`, dengan aturan edit in-place;
  - memasang hook dan cron dari `AUTOMATION.md`;
  - cek sehat;
  - daftar jebakan yang diambil dari DANWA `DEPLOY.md` §9 dan masih berlaku.
- [ ] **Step 7: Commit** `feat: paket pasang vm muse (start idempotent, loop penjaga, tunnel, hook sehat)`.

### Task 10: Laporan spike dan gerbang

**Files:**
- Create: `docs/SPIKE.md`

- [ ] **Step 1: Tulis `docs/SPIKE.md`.** Isinya tabel syarat PRD §8, dengan status LOLOS/GAGAL, bukti (perintah dan hasilnya), dan catatan untuk setiap syarat:
  - binary Linux statis;
  - login Google;
  - queue database di SQLite;
  - scheduler;
  - kolom terenkripsi;
  - panel ozorapanel + `/api/auth/saya`;
  - `/mcp` dari Claude Code (`rmcp` atau manual);
  - VPS pulih setelah restart;
  - VM MUSE: jalan, egress lewat proxy + CA, dan pulih sendiri setelah restart.

  Tambahkan juga hal di API Laravel Rust yang mengejutkan dan perlu diingat di Rencana 2–7.
- [ ] **Step 2: Uji di VM MUSE yang asli.** Uji ini butuh pemilik atau MUSE.
  - Buat issue di repo ULTIWA, dalam Bahasa Indonesia, berisi langkah dari `deploy/muse/README.md`:
    pasang, isi `.env`, `start-ultiwa.sh`, lalu cek `/up` lokal dan publik.
  - Minta juga uji ini: Kirim `/me` dan login Google dari VM (membuktikan egress + CA), lalu restart
    VM sungguhan. Harapannya hook memulihkan stack tanpa campur tangan.
  - Hasil dari MUSE ditempel ke `SPIKE.md`. Sampai hasilnya datang, statusnya "MENUNGGU".
- [ ] **Step 3: Commit** `docs: laporan spike rencana 1`.
- [ ] **Step 4: Gerbang.** Kalau ada syarat GAGAL, berhenti dan laporkan ke pemilik dengan pilihan sesuai PRD §8. Kalau semua LOLOS, tulis Rencana 2 secara rinci.
