# Laporan Spike — Rencana 1 ULTIWA (Fondasi)

Tanggal: 4 Desember 2026 · Lingkungan: VM MUSE (Linux x86_64, tanpa Docker)
Stack: Laravel Rust 0.2.0 (Rust 1.100.1, Laravel CLI 0.5.0), SQLite (WAL),
panel ozorapanel (driver `rest`, origin sama).

## Hasil gerbang PRD §8

| # | Syarat | Hasil | Bukti |
|---|--------|-------|-------|
| 1 | Build binary Linux x86_64 berhasil | **LOLOS** | `scripts/build-linux.sh` → `dist/ultiwa-linux-x86_64.tar.gz` (15 MB); binary 42 MB |
| 2 | Login Google jalan | **MENUNGGU PEMILIK** | Alur lengkap lolos test dengan `social::fake` (6/6 test masuk: buat user hanya untuk surel superadmin terverifikasi, tautan akun, penolakan surel lain/belum terverifikasi). Login live butuh GOOGLE_CLIENT_ID/SECRET milik ULTIWA + subdomain untuk callback `https://<subdomain>/auth/google/callback` — belum diberikan. Jalur darurat `masuk:tautan` terbukti LIVE (tautan → 302 → sesi → `/api/auth/saya` = superadmin) |
| 3 | Queue database di SQLite jalan | **LOLOS** | Tabel `jobs`/`failed_jobs`/`job_batches` ada di sqlite live; proses `queue:work` berjalan di bawah loop penjaga (ultiwa-ctl status: worker loop + proses) |
| 4 | Scheduler jalan | **LOLOS** | Proses `schedule:work` berjalan di bawah loop penjaga |
| 5 | Kolom terenkripsi jalan | **LOLOS** | `KoneksiKirim.api_key`/`webhook_secret` bertipe `Encrypted<String>`; test kirim 5/5 (simpan → DB tersandi → API hanya menampilkan `****`+4 terakhir) |
| 6 | Build panel disajikan binary; login → Google → `/api/auth/saya` dengan driver rest origin sama | **SEBAGIAN — panel LOLOS, kaki Google MENUNGGU PEMILIK** | Panel produksi ter-build ke `app/public` (index.html + 74 aset), tersaji dari binary di `/` dan semua rute SPA (200); driver rest memakai `window.location.origin` + header `X-XSRF-TOKEN` untuk non-GET. Kaki Google menunggu kredensial (lihat #2); kaki login terbukti lewat tautan darurat pada origin yang sama |
| 7 | `/mcp` dengan satu tool contoh bisa dipanggil | **LOLOS** | JSON-RPC manual di `POST /mcp`: token Bearer SHA-256 (tabel `token_mcp`), tool `ringkasan` menjawab live di stack VM (mode_jalur/mode_usaha/nomor tersamar/versi); tanpa token → 401; token cakupan `baca` memanggil tool ubah → error -32001. Test mcp 6/6. Catatan: implementasi JSON-RPC manual (fallback di plan) karena router Laravel Rust berbasis handler dan tidak mengekspos mounting layanan Axum mentah untuk rmcp |
| 8a | Binary statis musl | **LOLOS** | `file`: *static-pie linked*, 0 segmen INTERP, `ldd`: tidak ada dependensi dinamis |
| 8b | HTTP client keluar lewat proxy tanpa auth + CA egress | **MENUNGGU PEMILIK** (kaki panggilan live) | Wiring terbukti: start-ultiwa.sh menulis `egress-proxy.env` tanpa userinfo + `SSL_CERT_FILE`/`NODE_EXTRA_CA_CERTS` ke CA egress; unduhan toolchain & panel lewat proxy tanpa auth berhasil dari VM. Panggilan live dari binary (Google token exchange, Kirim `/me`) belum bisa dibuktikan tanpa kredensial pemilik |
| 8c | Stack pulih sendiri setelah semua proses dimatikan | **LOLOS** | `uji-lokal.sh` SEMUA LOLOS: (a) start→/up 200, (b) start kedua tanpa duplikat, (c) proses web dibunuh→pulih ≤10 dtk, (d) stop total + pidfile dibersihkan + start tanpa env proxy→naik & egress-proxy.env lama utuh, (e) log append-only |

## Hasil test

- Backend: `cargo test` — 29 test LOLOS (masuk 6, tautan 3, pengaturan 4, kirim 5, mcp 6, spa 3, api 1, sehat 1).
- Panel: `pnpm typecheck` bersih, `pnpm lint` 0 error, `pnpm test` 94/94, `pnpm build` sukses.

## Adaptasi dari plan (jujur)

1. **Tanpa Docker di VM ini** (sandbox memblokir netns): build musl dilakukan
   native — rustup target `x86_64-unknown-linux-musl`, compiler C = `zig cc`
   (musl.cc gcc segfault di VM ini), linker final = `rust-lld` (zig cc
   menambahkan crt sendiri → simbol `_start_c` ganda). Dockerfile +
   compose.yaml tetap ditulis untuk VPS, **belum teruji** (tidak ada Docker
   di VM); uji restore SQLite di VPS = MENUNGGU (butuh VPS/Docker).
2. **ozorapanel** diambil sebagai tarball codeload GitHub (git clone gagal
   TLS di VM). Screenshot PNG di `panel/docs/tangkapan-layar/` tidak ikut
   ter-push (push_files khusus UTF-8).
3. **Port VM**: binary berjalan langsung di 127.0.0.1:9010 (env
   `SERVER_HOST`/`SERVER_PORT` — nama env framework, bukan HOST/PORT).
4. Kolom tambahan `cakupan` (teks, JSON) di `koneksi_kirim` untuk menyimpan
   scopes dari Kirim `/me`; `webhook_secret` = `str::random(64)` alfanumerik.
5. Daftar superadmin bawaan di panel dikosongkan — backend (env
   `ULTIWA_SUPERADMIN_EMAIL`) satu-satunya penentu; dua test template
   disesuaikan.
6. Rute `/` sekarang menyajikan panel (sebelumnya JSON versi bawaan
   scaffold) — commit perbaikan terpisah.

## Yang menunggu pemilik

1. **Subdomain** untuk ULTIWA → token tunnel Cloudflare + `APP_URL`.
2. **Google client** (ID + secret) untuk ULTIWA + daftarkan callback.
3. **API key Kirim** asli → uji live `GET /me` dari binary lewat proxy.
4. **VPS/Docker** untuk menguji paket compose + restore cadangan.

## Rekomendasi gerbang

Semua syarat yang bisa dibuktikan di VM **LOLOS**; tidak ada syarat yang
GAGAL. Empat item MENUNGGU PEMILIK bersifat kredensial/keputusan pemilik,
bukan kegagalan framework. Rekomendasi: **lanjut ke Rencana 2** sambil
pemilik menyiapkan subdomain + Google client + API key Kirim; bila salah
satu panggilan live itu gagal nanti, evaluasi ulang sesuai PRD §8.
