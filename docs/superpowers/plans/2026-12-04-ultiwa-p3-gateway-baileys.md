# ULTIWA Rencana 3 — Gateway Unofficial (Node + Baileys) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** ULTIWA punya gateway Node + Baileys milik sendiri (`gateway/`): satu proses untuk banyak
nomor unofficial, penautan QR/pairing-code dengan penjaga keras nomor DANWA, pesan masuk diteruskan
ke endpoint internal panel dan tersimpan sebagai percakapan, kirim keluar lewat kontrak jalur §9.2,
status per nomor dilaporkan ke panel, dan gateway terpasang sebagai layanan `gateway` di VM MUSE —
semua teruji dengan socket WA palsu (tanpa menautkan nomor asli).

**Architecture:** Gateway = Node ESM tanpa framework HTTP (node:http), logika inti di
`gateway/lib/manager.js` (`NomorManager`) dengan *socket factory* yang bisa disuntik untuk test;
factory asli di `gateway/lib/baileys.js` (Baileys 7 rc13 + tambalan produksi DANWA: HttpsProxyAgent
default-import, pin versi WA). Gateway hanya mendengar 127.0.0.1:13716, diautentikasi token bersama
`GATEWAY_TOKEN` (env deploy, tidak masuk repo). Panel (Rust) menambah: klien gateway di
`app/src/gateway/`, endpoint internal `POST /internal/gateway/pesan|status` (token, tanpa sesi),
API panel `/api/nomor/unofficial*`, dan wiring `jalur::kirim_pesan` unofficial → gateway.
Sesi Baileys per nomor di `data/wa-credentials/<nomor>/` (deploy, tidak masuk repo); status per
nomor juga ditulis gateway ke `data/wa-status/<nomor>.json` untuk health check.

**Tech Stack:** Node ≥20 (ESM, `node:test`), baileys `7.0.0-rc13`, https-proxy-agent `^5.0.1`,
pino; Rust ≥1.99 `laravel-rust` 0.2 (klien HTTP framework, fake-able); panel ozorapanel (React 19,
`qrcode` untuk render QR di browser).

**Spec:** [`docs/PRD.md`](../../PRD.md) §3.1–3.2, §4 no.4, §6 (anti-goal 428 + rahasia), §7
(gateway + pelajaran VM), §9.2, §9.3 · Peta: [`2026-12-04-ultiwa-roadmap.md`](2026-12-04-ultiwa-roadmap.md)
· Fondasi: [`2026-12-04-ultiwa-p1-fondasi.md`](2026-12-04-ultiwa-p1-fondasi.md) ·
Sebelumnya: [`2026-12-04-ultiwa-p2-usaha-percakapan.md`](2026-12-04-ultiwa-p2-usaha-percakapan.md)

## Global Constraints

- Jangan pernah menjalankan atau menulis `sudo`, `su`, atau `doas`.
- **JANGAN menautkan nomor WhatsApp asli apa pun.** Pairing live = MENUNGGU PEMILIK (nomor baru).
- **Nomor DANWA `6285110504778` DILARANG KERAS** ditautkan ke ULTIWA (PRD §6, perang 428):
  panel menolaknya 422 sebelum memanggil gateway; gateway juga menolaknya sebagai lapis kedua.
  Sesi/kredensial/gateway DANWA (127.0.0.1:13715, `~/workspace/danwa-deploy/`) = referensi baca-saja.
- `GATEWAY_TOKEN` dan rahasia lain: hanya di `data/.env` deploy / env proses. Tidak masuk repo,
  log, atau output test. Gateway mengikat 127.0.0.1 saja, tidak pernah publik.
- Pelajaran DANWA yang WAJIB di kode gateway:
  (a) `HttpsProxyAgent` dari https-proxy-agent v5 sebagai **default import** (named import merusak
      ESM loader), diteruskan sebagai `agent` + `fetchAgent`; env proxy tanpa kredensial dari
      `egress-proxy.env` deploy; `NODE_EXTRA_CA_CERTS` ke CA egress.
  (b) Versi WA: `fetchLatestBaileysVersion()` dengan cadangan pin keras `[2, 3000, 1056554060]`
      (nilai pin dari `whatsapp.js` DANWA terpasang) bila fetch gagal / mengembalikan versi bawaan
      pustaka `2.3000.1035194821` yang ditolak (405).
  (c) Status per nomor: `connected` / `reconnecting` / `slow-retry` (retry tiap 15 menit untuk
      kode yang bisa dicoba lagi) / `qr` / `needs-manual`; ditulis ke berkas status per nomor DAN
      dilaporkan ke panel (`POST /internal/gateway/status`).
  (d) Satu nomor satu gateway: peta in-process + kunci direktori sesi; start kedua untuk nomor
      yang sama ditolak. Kode 428 (connectionReplaced) → nomor dihentikan, TANPA loop melawan.
  (e) Kode putus 401/403/405/411/440/515 yang berulang → `needs-manual`, berhenti mencoba.
      TIDAK ada reconnect paksa beruntun pada penolakan (anti-goal §6).
  (f) Webhook gateway → panel SELALU ke `http://127.0.0.1:9010/internal/...`, tidak pernah URL publik.
- Kirim keluar membawa `idempotency_key`; gateway men-dedupe per (nomor, key) — kirim ulang dengan
  key sama mengembalikan hasil pertama tanpa mengirim dua kali.
- Bentuk balasan JSON panel: `{ "success": bool, "data": ..., "message": string|null }`.
  Galat kirim unofficial memakai envelope galat yang sama dengan official (`GalatKirimPesan`).
- Seam grup (untuk Rencana 6): gateway meneruskan pesan grup juga (`grup=true`, `grup_id`,
  `nama_grup`). Panel menyimpan pesan grup HANYA bila baris `grup` untuk `grup_id` itu sudah ada;
  di Rencana 3 tabel `grup` belum ada → panel mengakui-dan-buang (acknowledge 200, `disimpan:false`)
  dengan log hitungan. Pesan 1-on-1 (`grup=false`) tersimpan penuh lewat `percakapan::impor`.
- Layanan hanya dikendalikan lewat `ultiwa-ctl.sh` / `start-ultiwa.sh` — tidak ada `pkill -f`.
- `node_modules/`, sesi/kredensial WA, `.env`, `*.sqlite`, `target/`, hasil `dist/` panel TIDAK
  masuk GitHub.

## Review Focus

1. Penautan nomor DANWA `6285110504778` → 422 di panel DAN ditolak gateway; tidak ada jalur kode
   yang bisa melewatinya. Task 4 & 2.
2. 428 → nomor berhenti total (tidak ada timer reconnect yang hidup). 405 berulang → pin versi
   dipakai, lalu `needs-manual`. Task 2 (test socket palsu).
3. Kirim dengan `idempotency_key` sama dua kali → WhatsApp hanya menerima satu pesan. Task 2 & 3.
4. Endpoint internal panel: token salah/tidak ada → 401; token benar → pesan 1-on-1 tersimpan,
   pesan grup diakui-tapi-dibuang (belum ada tabel grup). Task 4.
5. Gateway tidak terjangkau dari luar: bind 127.0.0.1:13716; URL publik tidak mengeksposnya. Task 6.
6. DANWA tetap 200 dan tidak tersentuh selama seluruh rencana. Task 6.

---

### Task 1: Kerangka gateway + NomorManager (socket palsu, tanpa Baileys asli)

**Files:**
- Create: `gateway/package.json`, `gateway/lib/manager.js`, `gateway/lib/panel.js`, `gateway/lib/http.js`, `gateway/test/manager.test.js`, `gateway/test/http.test.js`

**Interfaces:**
- Produces:
  - `NomorManager({ buatSocket, panel, dirSesi, dirStatus, tokenDitolak:Set, jedaReconnectMs=5000, jedaSlowRetryMs=15*60_000, maksPercobaanCepat=3, maksKodeManual=2 })`.
    `buatSocket(nomor, { onPesan, onUpdate }) -> Promise<SocketPalsu|SocketAsli>`; socket punya
    `ev.on('connection.update'|'messages.upsert')`, `sendMessage(jid,{text})`, `requestPairingCode(nomor)`,
    `logout()`, `end()`.
  - Status nomor: `{ nomor, status, qr, pairing_code, sejak, alasan, percobaan }`; `setStatus()`
    menulis `dirStatus/<nomor>.json` + memanggil `panel.laporStatus()` (kegagalan lapor tidak fatal).
  - `mulai(nomor, { pairing })`: tolak nomor di `tokenDitolak` (DANWA) → galat `nomor-ditolak`;
    tolak bila nomor sudah aktif (ada di peta) → `sudah-aktif`; buat socket; update `qr` →
    status `qr` (+minta pairing code bila diminta & `creds.registered` belum true).
  - Penanganan `connection.update`: `open` → `connected` (reset penghitung); `close` dengan
    `statusCode`: 428 → berhenti + `needs-manual` (alasan `connection-replaced`); 401/403/405/411/440/515
    → penghitung kode-manual naik; mencapai `maksKodeManual` → berhenti + `needs-manual`; selain itu
    (kode bisa-coba-lagi / tanpa kode) → `reconnecting` + jadwalkan `mulai`-ulang setelah
    `jedaReconnectMs`; percobaan cepat habis → `slow-retry` + jadwal `jedaSlowRetryMs`.
  - `kirim(nomor, tujuan, isi, idempotencyKey)`: nomor harus `connected`; dedupe peta
    `(nomor|key) -> hasil`; JID = `<tujuan>@s.whatsapp.net`; hasil `{ id }` dari socket.
  - `berhenti(nomor, { hapusSesi })`: batalkan timer, `logout()` bila `hapusSesi`, `end()`,
    hapus dari peta (+ hapus dir sesi bila `hapusSesi`).
  - `panel.js`: `KlienPanel({ base, token, fetchImpl })` → `kirimPesan(payload)` POST
    `/internal/gateway/pesan`, `laporStatus(payload)` POST `/internal/gateway/status`, header
    `x-gateway-token`; tidak pernah melempar (kegagalan dicatat, pemanggil tetap jalan).
  - `http.js`: `buatServer({ manager, token })` node:http di 127.0.0.1 — auth token constant-time
    (SHA-256 kedua sisi) untuk semua rute kecuali `GET /sehat`:
    `POST /nomor {nomor, pairing?}`, `GET /nomor`, `GET /nomor/:nomor/status`,
    `POST /nomor/:nomor/kirim {tujuan, isi, idempotency_key}`, `POST /nomor/:nomor/kode`,
    `DELETE /nomor/:nomor`. Balasan `{ success, data, message }`.

- [ ] **Step 1: Tulis test `gateway/test/*.test.js` (gagal dulu)** dengan socket palsu EventEmitter:
  - tautan mulai → status `qr` membawa string QR dari update;
  - `open` → `connected` + `laporStatus` terpanggil dengan status `connected`;
  - putus kode bisa-coba-lagi (408) → `reconnecting`, socket baru dibuat setelah jeda (jeda disuntik 10 ms);
    percobaan cepat habis → `slow-retry`;
  - 405 dua kali → `needs-manual`, tidak ada socket baru sesudahnya;
  - 428 → berhenti, tidak ada reconnect walau ditunggu;
  - pesan masuk 1-on-1 → `panel.kirimPesan` menerima payload `grup:false`; pesan grup → `grup:true` + `grup_id` + `nama_grup`;
  - `kirim` dua kali key sama → `sendMessage` terpanggil sekali, hasil sama;
  - nomor DANWA ditolak `mulai()`; start kedua nomor sama ditolak;
  - HTTP: tanpa token → 401; token benar → POST /nomor 200, GET status 200.
- [ ] **Step 2: Jalankan `node --test gateway/test/`.** Harapan: FAIL (modul belum ada).
- [ ] **Step 3: Implementasi** `manager.js`, `panel.js`, `http.js`, `package.json` (deps dikunci di Task 2).
- [ ] **Step 4: Jalankan test.** Harapan: PASS.
- [ ] **Step 5: Commit** `feat: kerangka gateway baileys (manager, http internal, klien panel) + test socket palsu`.

### Task 2: Factory Baileys asli + server.js

**Files:**
- Create: `gateway/lib/baileys.js`, `gateway/server.js`, `gateway/.gitignore`
- Modify: `gateway/package.json` (deps: `baileys@7.0.0-rc13`, `https-proxy-agent@^5.0.1`, `pino`)

**Interfaces:**
- Consumes: `NomorManager`, `buatServer`, `KlienPanel` (Task 1).
- Produces:
  - `buatSocketBaileys(nomor, { dirSesi, onPesan, onUpdate })`: `useMultiFileAuthState(dirSesi/<nomor>)`,
    `fetchLatestBaileysVersion()` + pin cadangan `[2, 3000, 1056554060]`, `HttpsProxyAgent`
    **default import** dari env `HTTPS_PROXY`/`https_proxy` sebagai `agent`+`fetchAgent`,
    `makeCacheableSignalKeyStore`, logger pino level `warn`, abaikan JID newsletter/status-broadcast.
    `messages.upsert` (tipe `notify` saja, bukan `fromMe`) dinormalisasi →
    `onPesan({ pengirim, grup, grup_id, nama_grup, teks, media, waktu, id_eksternal, nama_kontak })`
    (teks dari conversation/extendedText/caption; grup dari JID `@g.us`).
  - `server.js`: baca env `GATEWAY_TOKEN` (wajib; tanpa token → keluar dengan pesan jelas),
    `GATEWAY_PORT=13716`, `PANEL_INTERNAL_URL=http://127.0.0.1:9010`, `WA_CRED_DIR`, `WA_STATUS_DIR`;
    `tokenDitolak = { 6285110504778 }`; pulihkan nomor yang punya sesi (`creds.json` ada) saat boot
    (auto-reconnect PRD §4 no.4); dengar 127.0.0.1 saja.

- [ ] **Step 1: Implementasi** mengikuti pola `whatsapp.js` DANWA terpasang (baca-saja) untuk
  versi/proxy/auth-state — TANPA kode MPWA lain (tidak ada MySQL/socket.io/controllers).
- [ ] **Step 2: Uji asap lokal:** `node --check` semua berkas; jalankan server dengan token uji +
  direktori sementara → `GET /sehat` 200, `GET /nomor` tanpa token 401, dengan token 200 `[]`;
  matikan. TIDAK menautkan nomor apa pun.
- [ ] **Step 3: Jalankan `node --test gateway/test/`** — tetap PASS (factory asli tidak dipakai test).
- [ ] **Step 4: Commit** `feat: factory baileys asli (proxy egress + pin versi) dan server gateway`.

### Task 3: Panel — klien gateway + wiring jalur unofficial

**Files:**
- Create: `app/src/gateway/mod.rs`
- Modify: `app/src/config/services.rs` (env `GATEWAY_URL` default `http://127.0.0.1:13716`, `GATEWAY_TOKEN`), `app/src/lib.rs`, `app/src/jalur/mod.rs`, `app/src/testing.rs` (env uji `GATEWAY_TOKEN=token-uji-gateway`)
- Test: `app/tests/jalur.rs` (perbarui + tambah)

**Interfaces:**
- Produces:
  - `gateway::KlienGateway::baru()` dari config; metode `mulai(nomor, pairing)`, `status(nomor)`,
    `kirim(nomor, tujuan, isi, idempotensi) -> Result<String, GalatGateway>`, `kode(nomor)`,
    `hapus(nomor)` — semua membawa header `x-gateway-token`, timeout 20 detik, tanpa retry POST.
    `enum GalatGateway { TakTerjangkau, Ditolak(String), Lain(String) }`.
  - `jalur::kirim_pesan` unofficial → `KlienGateway::kirim` (id eksternal dari gateway);
    tak terjangkau → `GalatKirimPesan::TakTerjangkau` ("Gateway tidak bisa dihubungi");
    gateway menolak (nomor tak terhubung dsb.) → `Lain(pesan gateway)`.
  - `jalur::kirim_template` unofficial → `Lain("Template tidak didukung jalur unofficial — kirim teks biasa")`.

- [ ] **Step 1: Perbarui test jalur (gagal dulu):**
  - `unofficial_lewat_gateway`: fake HTTP `127.0.0.1:13716/nomor/<n>/kirim` → 200 `{success:true,data:{id:"wa.1"}}`;
    assert id + header `x-gateway-token` ada + body memuat `idempotency_key`.
  - `unofficial_gateway_mati`: tanpa fake sukses (balasan 500 dari fake) → galat `TakTerjangkau`/502-ish, BUKAN terkirim.
  - Ganti `unofficial_gateway_belum_tersedia` lama: perilaku baru = memanggil gateway (test di atas menggantikannya).
- [ ] **Step 2: Jalankan `cargo test --test jalur`.** Harapan: FAIL.
- [ ] **Step 3: Implementasi** klien + wiring.
- [ ] **Step 4: Jalankan test.** Harapan: PASS (termasuk test official lama).
- [ ] **Step 5: Commit** `feat: klien gateway panel + jalur unofficial berkirim lewat gateway`.

### Task 4: Panel — endpoint internal gateway + API unofficial (penjaga DANWA)

**Files:**
- Create: `app/src/http/handlers/gateway_internal.rs`, `app/database/migrations/0011_01_01_000000_nomor_status_pada.rs`, `app/tests/gateway.rs`
- Modify: `app/src/http/handlers/mod.rs`, `app/src/http/handlers/nomor.rs` (atau handler unofficial di berkas yang sama), `app/src/models/nomor.rs` (kolom `status_pada`), `app/src/routes/web.rs`

**Interfaces:**
- Produces:
  - Migrasi 0011: `nomor.status_pada` timestamp nullable.
  - `POST /internal/gateway/pesan` (tanpa sesi, CSRF off seperti `/mcp`): header `x-gateway-token`
    dibandingkan constant-time dengan env `GATEWAY_TOKEN` (env kosong → 503). Body
    `{ nomor, pengirim, grup, grup_id?, nama_grup?, teks?, media?, waktu, id_eksternal?, nama_kontak? }`.
    Nomor tak dikenal → 404. `grup=false` → `PesanMasuk` → `percakapan::impor` → `{diterima:true, disimpan:<baru>}`.
    `grup=true` → seam Rencana 6: belum ada tabel `grup` → `{diterima:true, disimpan:false, alasan:"grup-belum-terdaftar"}` (200, tanpa baris pesan).
  - `POST /internal/gateway/status` `{ nomor, status }` → perbarui `nomor.status` + `status_pada=now`
    (status gateway: connected/reconnecting/slow-retry/qr/needs-manual) → `{diterima:true}`.
  - API panel (wajib login):
    - `POST /api/nomor/unofficial { nomor }` → validasi `nomor_valid`; mode_jalur `cloud` → 422;
      **nomor `6285110504778` → 422 "Nomor ini dipakai DANWA — tidak boleh ditautkan ke ULTIWA"**;
      baris nomor connected (`status=connected|terhubung`) → 422 sudah terhubung; upsert baris
      unofficial → `KlienGateway::mulai` → balas `{ nomor, status, qr, pairing_code }` dari gateway;
      gateway tak terjangkau → 502 (baris tetap ada, status `belum-terhubung`).
    - `GET /api/nomor/unofficial/{nomor}/status` → tanya gateway, simpan status terbaru ke baris,
      balas `{ nomor, status, qr, pairing_code, status_pada }`; gateway mati → balas status tersimpan.
    - `POST /api/nomor/unofficial/{nomor}/kode` → `KlienGateway::kode` → `{ pairing_code }`.
    - `DELETE /api/nomor/unofficial/{nomor}` → `KlienGateway::hapus` (logout + hapus sesi) lalu
      hapus baris nomor → 204. (Percakapan lama: baris percakapan menunjuk nomor_id — penghapusan
      baris nomor hanya untuk nomor tanpa percakapan; bila ada percakapan → status `terputus` saja.)

- [ ] **Step 1: Tulis test `app/tests/gateway.rs` (gagal dulu):**
  - internal pesan: token salah → 401; tanpa token → 401; token benar 1-on-1 → 200 + `percakapan`/`pesan` tersimpan; duplikat `id_eksternal` → tetap 1 pesan; grup → 200 `disimpan:false` + nol pesan; nomor tak dikenal → 404.
  - internal status: token benar → `nomor.status == "connected"` + `status_pada` terisi.
  - penjaga DANWA: POST `/api/nomor/unofficial {nomor:"6285110504778"}` (login) → 422, nol panggilan ke gateway (fake mencatat 0 request).
  - mulai tautan: fake gateway POST `/nomor` → `{status:"qr", qr:"QR-UJI"}` → API balas qr sama + baris nomor unofficial ada; mulai kedua saat connected → 422.
  - status API mem-proxy + menyimpan status gateway; DELETE → gateway terpanggil + baris hilang.
  - tanpa login: semua API unofficial → 401.
- [ ] **Step 2: Jalankan `cargo test --test gateway`.** Harapan: FAIL.
- [ ] **Step 3: Implementasi** migrasi + handler internal + handler API + rute.
- [ ] **Step 4: Jalankan test + suite penuh `cargo test`.** Harapan: PASS.
- [ ] **Step 5: Commit** `feat: endpoint internal gateway + api nomor unofficial (penjaga nomor danwa)`.

### Task 5: Panel UI — seksi unofficial di halaman Nomor

**Files:**
- Create: `panel/src/lib/qr.ts` (pembungkus `qrcode` → data URL) — atau inline di halaman
- Modify: `panel/src/routes/_app/nomor.tsx`, `panel/package.json` (+ `qrcode`, dev `@types/qrcode`), `panel/pnpm-lock.yaml`
- Test: suite panel yang ada (`pnpm test`) tetap hijau

**Interfaces:**
- Consumes: API Task 4 + `GET /api/pengaturan` (mode_jalur), `GET /api/nomor`.
- Produces (seksi Unofficial, hanya bila `mode_jalur != cloud`):
  - Form tambah nomor (input nomor) → POST mulai tautan → tampilkan QR (gambar dari string QR via
    `qrcode`) + tombol "Minta kode pairing" → kode tampil bila ada.
  - Per nomor unofficial: lencana status (connected/reconnecting/slow-retry/qr/needs-manual/
    belum-terhubung), polling `GET .../status` tiap 3 detik selama status belum final
    (`qr`/`reconnecting`), QR/kode pairing tampil selama `qr`, tombol Putuskan/Hapus (DELETE,
    dengan konfirmasi).
  - Nomor DANWA yang ditolak tampil sebagai pesan galat dari API (422) — tanpa penanganan khusus.

- [ ] **Step 1: Tambah dependensi `qrcode`** ke panel (install lewat proxy egress).
- [ ] **Step 2: Implementasi seksi unofficial** di `nomor.tsx` menggantikan empty state Rencana 2.
- [ ] **Step 3: Verifikasi panel.** typecheck + lint + test + build hijau; `app/public` terbarui dari build.
- [ ] **Step 4: Commit** `feat: halaman nomor — tautan unofficial (qr/pairing), status live, putuskan`.

### Task 6: Deploy — layanan gateway, health, verifikasi live

**Files:**
- Modify: `deploy/muse/start-ultiwa.sh`, `deploy/muse/ultiwa-ctl.sh`, `deploy/muse/ultiwa-health.sh`, `deploy/muse/AUTOMATION.md` (salinan identik di `~/workspace/ultiwa-deploy/`)
- Create (hanya di deploy, tidak di repo): `~/workspace/ultiwa-deploy/gateway/` (salinan `gateway/` sumber + `node_modules` terpasang di sana)

**Interfaces:**
- `start-ultiwa.sh`: pastikan `GATEWAY_TOKEN` ada di `data/.env` (buat acak 48 hex bila belum ada,
  JANGAN dicetak ke log); salin `gateway/` sumber → deploy bila berubah (lewati `node_modules`);
  `npm install --omit=dev` di folder deploy gateway bila `node_modules` belum ada; nyalakan loop
  `gateway`: `env GATEWAY_PORT=13716 PANEL_INTERNAL_URL=http://127.0.0.1:9010 WA_CRED_DIR=$DATA/wa-credentials
  WA_STATUS_DIR=$DATA/wa-status node $DEPLOY/gateway/server.js` (env proxy + token dimuat dari
  `egress-proxy.env` + `data/.env`).
- `ultiwa-ctl.sh`: daftar layanan menjadi `web worker scheduler gateway`.
- `ultiwa-health.sh`: cek loop gateway + `GET 127.0.0.1:13716/sehat`; ringkasan status nomor dari
  `data/wa-status/*.json`: nomor `qr`/`needs-manual` lebih dari 30 menit → baris `PERHATIAN: ...`
  (hanya lapor — TIDAK me-restart, TIDAK mengubah exit code kesehatan layanan).

- [ ] **Step 1: Perbarui skrip deploy** (repo + salinan deploy, jaga tetap identik).
- [ ] **Step 2: Suite penuh:** `cargo test` hijau; panel hijau; `node --test` gateway hijau.
- [ ] **Step 3: Build statis** `ULTIWA_BUILD_LOCAL=1 sh scripts/build-linux.sh`; pasang tarball;
  salin gateway ke deploy + `npm install`; `./bin/ultiwa migrate` (migrasi 0011 jalan).
- [ ] **Step 4: Restart** `ultiwa-ctl.sh restart` (termasuk gateway) — hanya lewat ctl.
- [ ] **Step 5: Verifikasi live:**
  - `https://chat.ozolab.id/up` → 200; tanpa login `GET /api/nomor` → 401; rute SPA `/nomor` → 200.
  - `GET http://127.0.0.1:13716/sehat` → 200 lokal; gateway TIDAK terjangkau lewat URL publik
    (bind 127.0.0.1 — cek `ss`/curl ke IP non-loopback gagal).
  - `GET /nomor` gateway dengan token deploy → 200 `[]` (belum ada nomor tertaut — benar).
  - `https://unofficial.edorabmadhani.my.id` (DANWA) → 200.
- [ ] **Step 6: Commit** `feat: deploy gateway sebagai layanan ultiwa + health status nomor` + dokumen ini diperbarui (kotak centang + catatan eksekusi).

## Catatan eksekusi (diisi saat penutup Rencana 3)

_(kosong — diisi pelaksana)_

## Yang menunggu pemilik (tidak memblokir Rencana 3)

- **Nomor WA BARU** untuk pairing live ULTIWA (JANGAN nomor WA-Asisten DANWA `6285110504778`,
  jangan nomor yang sedang dipakai OSC/DANWA) → uji tautan QR/pairing sungguhan + kirim/terima live.
