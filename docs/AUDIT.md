# Audit Akhir — Rencana 1 ULTIWA

Tanggal: 4 Desember 2026 · Auditor: agen pembangun (audit ulang pasca-build,
sesuai perintah pemilik) · Cakupan: kode, keamanan PRD §6, sinkronisasi
GitHub, ketahanan runtime di VM MUSE.

## 1. Uji bersih (diulang dari nol)

| Suite | Hasil |
|-------|-------|
| `cargo test` (semua target) | **29 lolos, 0 gagal** (api 1, sehat 1, masuk 6, tautan 3, pengaturan 4, kirim 5, mcp 6, spa 3) |
| Panel `pnpm typecheck` | bersih |
| Panel `pnpm lint` | 0 error (13 warning bawaan template) |
| Panel `pnpm test` | **94/94 lolos** (5 berkas) |
| Panel `pnpm build` | sukses → `app/public/index.html` + 74 aset |

## 2. Keamanan (PRD §6)

- **Rute tanpa login** (probe live ke stack VM, tanpa cookie): `/api/pengaturan`,
  `/api/kirim`, `/api/mcp/token`, `/api/auth/saya` → semua **401**. Yang boleh
  publik hanya: `/up` (200), halaman panel/SPA, `/masuk/tautan/{nonce}`
  (token bertanda tangan), `/auth/google/callback`, dan `/api/auth/google`
  (saat ini 404 karena kredensial Google belum dipasang — rute login memang
  belum aktif). Webhook Kirim **belum ada** di Rencana 1 (masuk rencana
  berikutnya); tidak ada rute webhook yang terbuka.
- **Rahasia di repo**: pemindaian pohon yang ter-push — tidak ada `.env`
  (hanya `.env.example` + `.env.production` berisi placeholder), tidak ada
  berkas sqlite, tidak ada token MCP/APP_KEY/secret asli. Surel pemilik hanya
  muncul sebagai data contoh di template ozorapanel (`data-contoh.ts`,
  data demo bawaan template, bukan kredensial) dan di dokumen plan sebagai
  placeholder. `.env` deploy asli hanya ada di `~/workspace/ultiwa-deploy/data/`
  (di luar repo).
- **Penyamaran**: API Kirim hanya mengembalikan `****`+4 digit terakhir
  (teruji di test kirim); tool MCP `ringkasan` menyamarkan nomor official.
- **Matriks MCP** (live): tanpa token → 401; token dicabut (DELETE) → 401;
  token cakupan `baca` memanggil tool ubah → ditolak -32001 (test mcp);
  token hanya disimpan sebagai hash SHA-256.
- **Tautan darurat** (live): pemakaian pertama → 302 + sesi; pemakaian kedua
  nonce yang sama → **403**; kedaluwarsa 10 menit teruji di test tautan (3/3).

## 3. Sinkronisasi GitHub

- Rantai commit `main` terverifikasi lewat `list_commits`: 5 commit docs awal
  + 13 commit build dengan pesan sesuai plan (lihat daftar di bawah).
- 213 path ter-push tercatat di manifes sinkronisasi lokal; **semua** ada di
  pohon lokal, tidak ada yang ter-push-tapi-hilang.
- Sampel 9 berkas lintas task dibandingkan blob SHA-1 lokal vs GitHub
  (`get_file_contents`): **identik semua** (mcp/mod.rs, kirim/mod.rs,
  masuk.rs, web.rs via commit perbaikan, ultiwa.tsx, rest.ts, uji-lokal.sh,
  build-linux.sh, Cargo.toml, package.json, SPIKE.md).
- Yang sengaja TIDAK ter-push: `app/.env`, sqlite uji, `target/`,
  `node_modules/`, hasil build panel di `app/public` (artefak build —
  sumbernya `panel/`), dan berkas biner (favicon.ico, sky.webp, 8 screenshot
  PNG panel) karena push_files khusus UTF-8.

## 4. Ketahanan

- `uji-lokal.sh` dijalankan ulang saat audit: **SEMUA LOLOS** — (a) start →
  /up 200; (b) start kedua → tetap 1 loop web; (c) proses web dibunuh →
  pulih ≤10 detik; (d) stop total + pidfile dibersihkan + start tanpa env
  proxy → naik, egress-proxy.env lama utuh; (e) log append-only.
- Hook `ultiwa-health` (60 dtk) aktif — dry-run: silent (sehat). Cron
  `ultiwa-watchdog` (20 mnt, pemilik goal) terpasang.
- **DANWA tidak terganggu**: proxy panel 127.0.0.1:8080 → 200, gateway
  127.0.0.1:13715 menjawab, URL publik unofficial.edorabmadhani.my.id → 200.
  mini-dns + edge-forwarder dipakai bersama, tidak diduplikasi.

## 5. Commit build (main, sesudah 5 commit docs)

| SHA | Pesan |
|-----|-------|
| 34f9a94d41 | feat: kerangka app Laravel Rust (sqlite, tanpa inertia) |
| e478d5ddf9 | feat: login google satu superadmin + balasan json |
| d5263270cc | feat: tautan masuk darurat sekali pakai |
| ea2af79dee | feat: pengaturan mode jalur, mode usaha, nomor pemilik |
| b6e3959ae3 | feat: koneksi kirim dengan api key terenkripsi |
| 40a5758f88 | feat: mcp server dengan token dan tool ringkasan |
| c239142fd3 + 4ee0c6aea9 + a9ea9c62f6 | feat: panel ozorapanel tersaji dari binary |
| bcb9533cda | feat: build linux statis + paket pasang vps (compose) |
| 9d0759e8f8 | feat: paket pasang vm muse (start idempotent, loop penjaga, tunnel, hook sehat) |
| 238c94db40 | fix: rute / menyajikan panel (spa), bukan json versi |
| cf299a6f41 | docs: laporan spike rencana 1 |

## 6. Temuan & sisa risiko

1. Tidak ada temuan keamanan yang menghalangi. Satu catatan: surel pemilik
   ada di data demo template ozorapanel (bukan rahasia; repo privat).
2. Item MENUNGGU PEMILIK di SPIKE.md tetap: login Google live, Kirim `/me`
   live, tunnel publik/subdomain, uji compose di VPS — semuanya butuh
   kredensial/keputusan pemilik, bukan perbaikan kode.
3. Paket Docker (Dockerfile/compose) belum teruji — VM ini tanpa Docker.

**Kesimpulan audit: LOLOS.** Build Rencana 1 selesai, live lokal, aman,
tersinkron, dan tangguh; gerbang Rencana 2 menunggu kredensial pemilik.
