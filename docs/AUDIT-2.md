# Audit Akhir — Rencana 2–7 ULTIWA

Tanggal: 4 Desember 2026 · Auditor: agen audit independen (bukan worker
pembangun Rencana 2–7) · Cakupan: uji bersih dari pohon saat ini, keamanan
PRD §6 (probe live), anti-goal §6 (graf kode + test), verifikasi live
`https://chat.ozolab.id`, ketahanan runtime VM MUSE, dan dampak ke DANWA.
Metode: tidak memercayai catatan eksekusi plan — semua angka di bawah
dihasilkan ulang oleh auditor pada 2026-12-04 ±21:15–21:30 WIB.
Tidak ada kode aplikasi yang diubah auditor; satu-satunya aksi tulis adalah
restart layanan `web` lewat `ultiwa-ctl.sh` (uji ketahanan §5) dan dokumen ini.

## 1. Uji bersih (diulang dari pohon saat ini)

| Suite | Klaim plan (akhir R7) | Hasil audit |
|-------|----------------------|-------------|
| `cargo test` (semua target) | 145/145 | **145 lolos, 0 gagal** — persis. Rincian per berkas: unit lib 11, ai 6, api 1, autoreply 8, bank 5, gateway 11, grup 6, jalur 6, kirim 5, latihan 7, masuk 6, mcp 7, mcp_lengkap 8, nomor 6, pengaturan 4, percakapan 6, provider_ai 6, report 8, ringkasan 2, sehat 1, sinkron 3, spa 3, tautan_masuk 3, template 5, usaha 5, webhook_kirim 6 |
| Panel `tsc --noEmit` (`panel/node_modules/.bin/tsc`) | bersih | **bersih, exit 0** |
| Panel lint (`oxlint --config .oxlintrc.json src`) | (R2/R3 mengklaim 0 error; R4–R7 tidak mengklaim lint) | **6 error + 26 warning, exit 1** — lihat Temuan M-1 |
| Panel `vitest run` | 94/94 | **94/94 lolos** (5 berkas: hitung 31, format 24, gambar 15, warna 14, peran 10) |
| Panel `vite build` | sukses | **sukses** (3,27 dtk, aset terbit ke `app/public`) |
| Gateway `node --test "gateway/test/*.test.js"` | 15/15 | **15/15 lolos** (manager + http; socket WA palsu) |

Catatan: `node --test gateway/test/` (bentuk direktori) gagal di Node 24
VM ini (`Cannot find module .../gateway/test`); pola glob di atas adalah
bentuk yang benar dan hijau. Bukan temuan kode.

## 2. Keamanan (PRD §6) — probe live tanpa login

Semua probe ke stack live (publik `https://chat.ozolab.id`, dicocokkan
dengan lokal `127.0.0.1:9010`):

- **GET /api/\* → 401 semua (18/18):** `/api/usaha`, `/api/nomor`,
  `/api/template`, `/api/percakapan`, `/api/bank`, `/api/sumber-data`,
  `/api/provider-ai`, `/api/fungsi-ai`, `/api/log-autoreply`,
  `/api/serah-terima`, `/api/latihan`, `/api/grup`, `/api/report`,
  `/api/ringkasan`, `/api/mcp/token`, `/api/pengaturan`, `/api/kirim`,
  `/api/auth/saya`.
- **POST /api/\* tanpa sesi → 419** (CSRF `PreventRequestForgery` menolak
  sebelum auth; dicoba: `/api/nomor/unofficial`, `/api/latihan`,
  `/api/report/buat`, `/api/grup/sinkron`, `/api/mcp/token`). Tetap
  tertolak total — tidak ada data/jalur yang bisa dicapai tanpa login —
  tapi statusnya 419, bukan 401. Lihat Temuan N-1.
- **/mcp:** tanpa token → **401**; token Bearer acak → **401** (publik dan
  lokal). Penegakan cakupan token `baca` (tool ubah ditolak `-32001`) dan
  daftar tool persis 18 diverifikasi dari test `mcp_lengkap.rs`
  (`daftar_tool_tepat_sesuai_prd`, `token_baca_ditolak_ubah_dan_tercatat`,
  `alasan_wajib_untuk_kirim_dan_setujui` — semua lolos di rerun §1) +
  inspeksi `app/src/mcp/mod.rs`. Token `baca` live TIDAK dibuat auditor:
  pembuatan token butuh sesi pemilik, dan auditor tidak mengarang
  kredensial/sesi. Ini keterbatasan cakupan yang dinyatakan terbuka.
- **Webhook `/webhook/kirim`:** nomor tak dikenal → **404** (live).
  Secret salah → **401** terverifikasi di test `webhook_kirim.rs::secret_salah_401`
  (lolos di rerun); handler memeriksa nomor dulu (404) baru secret (401)
  — `app/src/http/handlers/webhook_kirim.rs:45–57`, perbandingan secret
  konstan-waktu (`secret_sama`).
- **Gateway internal:** `ss -tlnp` — gateway ULTIWA dengar HANYA
  `127.0.0.1:13716`, web `127.0.0.1:9010`. `/sehat` lokal 200. Tidak ada
  listener ULTIWA di alamat non-loopback.
- **Pindai rahasia di pohon sumber** (di luar `node_modules`/`target`/`.git`):
  nilai deploy `GATEWAY_TOKEN`, `GOOGLE_CLIENT_SECRET`, `APP_KEY`, dan
  token tunnel Cloudflare (dari `ultiwa-deploy/data/`, dibandingkan tanpa
  dicetak) → **tidak ditemukan satu pun**. Pola generik (sk-…, ghp_…,
  AIza…, Bearer panjang, JWT) → **0 hit**. `app/.env` ada di pohon tapi
  isinya env scaffold/test: nilai `APP_KEY`/`GOOGLE_CLIENT_SECRET`-nya
  BERBEDA dari deploy (hash dibandingkan, nilai tidak dicetak), dan
  `.gitignore` repo mencakup `app/.env` + `app/storage/app/*.sqlite*`
  (4 sqlite di sana adalah DB test `refresh_database`, juga ter-gitignore).
  `.env` deploy asli hanya di `~/workspace/ultiwa-deploy/data/`.

## 3. Anti-goal (PRD §6) — bukti kode + test

- **(a) Satu jalur posting grup — LOLOS.** Graf grep `kirim_grup` di
  `app/src`: `KlienGateway::kirim_grup` (gateway/mod.rs:188) hanya dipanggil
  `report::kirim_ke_grup` (report/mod.rs:347); itu hanya dipanggil
  `report::setujui_report` (report/mod.rs:398); pemanggilnya tepat dua:
  handler panel `report::setujui` (handlers/report.rs:113) dan tool MCP
  `setujui_report` (mcp/alat/lengkap.rs:269). Scheduler `report:terbit`
  (console/report_terbit.rs) hanya MEMBUAT draf via `report::proses_terbit`
  — tidak ada panggilan kirim grup. Test gerbang: `report.rs::setujui_memposting_tepat_satu_kali`,
  `tolak_terminal_tidak_pernah_terkirim` — lolos.
- **(b) Auto-reply vs nomor sistem lama — LOLOS, dua lapis.** Mesin:
  `autoreply::proses` guard kedua `dipakai_sistem_lama` → catat "lewat",
  nol kirim (autoreply/mod.rs:59). API: `PATCH /api/nomor` menyalakan
  `auto_reply` pada nomor `dipakai_sistem_lama` → **422** (handlers/nomor.rs:118).
  Test: `autoreply.rs::sistem_lama_guard` — lolos.
- **(c) Penjaga nomor DANWA — LOLOS.** Panel: konstanta `NOMOR_DANWA`
  (handlers/nomor.rs:133), `POST /api/nomor/unofficial` menolak nomor itu
  dengan 422 sebelum menyentuh gateway. Gateway: blocklist sendiri di
  `gateway/server.js:15` (`NOMOR_DILARANG`). Test di tiga lapis:
  `gateway.rs` (panel), `manager.test.js` (`nomorDitolak`, `kode === 'nomor-ditolak'`),
  `http.test.js` (422 lewat HTTP gateway) — semua lolos. Auditor TIDAK
  memanggil endpoint live-nya (sesuai batasan tugas).
- **(d) MCP tepat 18 tool §9.5 — LOLOS.** `mcp/mod.rs::daftar_alat` memuat
  tepat 10 baca (`ringkasan`, `daftar_nomor`, `daftar_usaha`,
  `daftar_percakapan`, `baca_percakapan`, `cari_bank`, `daftar_grup`,
  `daftar_report`, `baca_report`, `hasil_latihan`) + 8 ubah
  (`kirim_balasan`, `jeda_bot`, `lanjutkan_bot`, `ubah_bank`, `tambah_bank`,
  `setujui_report`, `tolak_report`, `mulai_latihan`). Tidak ada tool
  rahasia/nomor/mode/auto-reply. Registri `TAMBAHAN` (mcp/mod.rs:65) kosong
  secara bawaan dan hanya dipakai test untuk mendaftarkan tool contoh.
  Test `daftar_tool_tepat_sesuai_prd` menegakkan daftar eksak — lolos.
- **(e) Report draft-first — LOLOS.** Lihat (a): tidak ada jalur scheduler
  yang mengirim ke grup; `report:terbit` berhenti di draf `menunggu` +
  notifikasi draf ke WA pemilik.

## 4. Verifikasi live

- `https://chat.ozolab.id/up` → **200**.
- Rute SPA → **200 semua (13/13):** `/`, `/percakapan`, `/nomor`, `/usaha`,
  `/bank`, `/latihan`, `/grup`, `/report`, `/pengaturan-ai`,
  `/serah-terima`, `/log-autoreply`, `/pengaturan/ultiwa`, `/kunci-api`.
- Rute demo yang dihapus (`/pengguna`, `/tagihan`) → **200 fallback SPA**
  (halaman tidak-ditemukan router), bukan halaman rusak — sesuai klaim R7.
- Gateway lokal `/sehat` → **200**. `ultiwa-health.sh` → **exit 0**
  ("SEHAT: ULTIWA web + gateway + /up 200 + sqlite ada"), sebelum dan
  sesudah uji ketahanan.
- Catatan transien: satu batch probe POST publik sempat timeout (000)
  lalu pulih sendiri pada pengulangan (401/419 dalam ±0,4 dtk). GET tidak
  terpengaruh. Lihat Temuan N-2.

## 5. Ketahanan (hanya lewat `ultiwa-ctl.sh` + `start-ultiwa.sh`)

- PID web sebelum: **11376**. `ultiwa-ctl.sh restart web` → web berhenti
  dan naik lagi, PID baru **22948**; lokal `/up` kembali **200** (±6 dtk).
- `start-ultiwa.sh` dijalankan kedua kali → idempotent: mini-dns,
  edge-forwarder, cloudflared "sudah jalan — dilewati"; `ultiwa-ctl.sh
  status` menunjukkan tepat **satu loop per layanan** (web 22938, worker
  11388, scheduler 11402, gateway 11420).
- Log append-only: `logs/web.log` **319 → 323 baris** melewati
  restart + start ulang (tidak terpotong).
- Label ctl "proses (sedang restart)" untuk web/gateway adalah quirk
  pencocokan pidfile-anak yang sudah tercatat sejak Rencana 2 — kedua
  layanan terbukti melayani 200; kosmetik, bukan regresi. Temuan N-3.

## 6. DANWA (read-only, tidak disentuh)

- **Saat audit: `https://unofficial.edorabmadhani.my.id` → 200** (±0,8 dtk),
  proxy lokal DANWA `127.0.0.1:8080` → 200, gateway DANWA `127.0.0.1:13715`
  mendengar.
- Kontras dengan penutupan Rencana 7 (±14:04–14:15 UTC) ketika publik
  DANWA 530 sementara lokalnya 200: siklus gagal tunnel DANWA itu SUDAH
  pulih oleh mekanisme DANWA sendiri pada saat audit ini. Metrik tunnel
  saat audit: ULTIWA `127.0.0.1:20242` `ha_connections = 2`; DANWA
  `127.0.0.1:20241` `ha_connections = 2`.
- Tidak ada bukti ULTIWA menyebabkan kegagalan DANWA tadi: log watchdog
  DANWA (dicatat worker R7) menunjukkan CONNECT timeout + cloudflared
  DANWA mati pada 14:04–14:07 UTC, SEBELUM restart deploy ULTIWA 14:08 UTC,
  dan tidak ada aksi deploy ULTIWA yang menyentuh proses/berkas DANWA.
  Status DANWA bukan temuan audit ULTIWA.

## 7. Temuan

**Blocker:** tidak ada. **Major:** tidak ada.

**Minor**
- **M-1 — Lint panel 6 error.** `oxlint` exit 1: 6 error `eslint(eqeqeq)`
  di halaman BARU ULTIWA — `grup.tsx:105` (×2), `latihan.tsx:172/186/210`,
  `log-autoreply.tsx:54`. Semuanya idiom `== null`/`!= null` (cek
  null-atau-undefined yang disengaja), bukan bug perilaku; 26 warning
  sisanya bawaan pola template. Klaim "lint 0 error" R2/R3 sudah tidak
  berlaku sejak halaman R5/R6 masuk. Perbaikan sepele (`== null` →
  `=== null || === undefined`, atau pengecualian aturan untuk idiom ini)
  — diserahkan ke pemilik sinkronisasi final, auditor tidak mengubah kode.

**Note**
- **N-1 — POST /api/\* tanpa sesi menjawab 419, bukan 401.** Penolakan
  CSRF framework mendahului auth. Keamanan §6 tetap terpenuhi (tidak ada
  yang bisa dicapai tanpa login), hanya semantik status yang berbeda dari
  GET (401). Panel resmi tidak terpengaruh (mengirim XSRF).
- **N-2 — Satu batch probe POST publik timeout lalu pulih.** Kemungkinan
  jeda tunnel/egress sesaat; pengulangan normal. Bila berulang, itu pola
  tunnel yang sama kelasnya dengan riwayat DANWA — pantau lewat hook
  `ultiwa-health`, bukan temuan kode.
- **N-3 — Label status ctl "sedang restart"** untuk web/gateway saat
  layanan sehat (quirk lama sejak R2, tercatat di plan R2/R6/R7).
- **N-4 — Cakupan MCP live terbatas.** Scope-enforcement token `baca`
  dibuktikan lewat test + kode, bukan token live, karena membuat token
  butuh sesi pemilik (auditor tidak mengarang kredensial).

## 8. MENUNGGU PEMILIK (konsolidasi Rencana 2–7)

1. **API key Kirim asli** → webhook/kirim/sinkron live; daftarkan URL
   webhook `https://chat.ozolab.id/webhook/kirim` + secret per koneksi di
   panel Kirim.
2. **Nomor WA BARU untuk ULTIWA** (bukan nomor DANWA/OSC) → pairing
   QR/kode live, sinkron grup, rekaman grup, dan report grup live.
3. **Provider AI asli** (key/9Router) untuk fungsi `balas`/`siswa`/`juri`/
   `report` + **konfigurasi OAuth preset** claude/codex/antigravity/grok
   (client_id + URL per preset di `.env` deploy; semua preset saat ini
   berstatus "belum dikonfigurasi — menunggu pemilik" secara jujur).
4. **Nomor pemilik di Pengaturan** terisi → draf report + notifikasi
   handoff terkirim ke WA pemilik.
5. **Uji runtime paket VPS (Docker compose)** di VPS asli — di VM ini
   hanya cek statis (tidak ada Docker).
6. Rekonsiliasi `pnpm install` sekali di mesin ber-pnpm untuk entri
   lockfile `qrcode-generator` yang ditulis tangan (catatan R3).

## 9. Kesimpulan

**PASS-WITH-NOTES.** Semua klaim terukur Rencana 2–7 terverifikasi ulang
persis (cargo 145/145, panel vitest 94/94 + typecheck bersih + build
sukses, gateway 15/15); seluruh probe keamanan §6 tertolak sebagaimana
mestinya; kelima anti-goal terbukti di kode dan test; live, ketahanan,
dan DANWA sehat. Satu-satunya kekurangan nyata adalah M-1 (lint 6 error
idiom `== null` di halaman baru) — minor, tidak menghalangi gerbang
sinkronisasi final, dan layak diperbaiki dalam commit final yang sama.
