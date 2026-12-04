# ULTIWA Rencana 4 — Auto-reply + Bank Jawaban + Data Live + Provider AI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** ULTIWA punya provider AI (API key + OAuth langganan), fungsi AI per peran, bank jawaban per usaha dengan placeholder data live (MCP/HTTP), dan mesin auto-reply OSC (handoff → bank ≥80% → AI) yang jalan di kedua jalur lewat `proses_pesan_masuk` bersama — semua teruji dengan fake HTTP (tanpa key/nomor asli).

**Architecture:** Modul Rust baru di `app/src/`: `ai/` (konfigurasi preset OAuth + `pemanggil_ai::panggil` + refresh token), `bank/` (mesin kecocokan murni + render placeholder), `sumber/` (klien data live MCP/HTTP), `autoreply/` (mesin keputusan + log). Tabel baru: `provider_ai`, `fungsi_ai`, `bank_jawaban`, `sumber_data`, `serah_terima`, `log_autoreply`; kolom baru: `usaha.gaya_bahasa`, `percakapan.terakhir_dibalas_pada`. Panel: halaman Pengaturan AI, Bank Jawaban (+Sumber Data), Log Auto-reply, Serah Terima.

**Tech Stack:** Rust ≥1.99 `laravel-rust` 0.2 (HTTP client framework, `client::fake` di test; kolom `Encrypted<String>` seperti `koneksi_kirim`); panel ozorapanel (React 19 + TanStack Router).

**Spec:** [`docs/PRD.md`](../../PRD.md) §4 no.2/6/7, §6 (anti-goal: dua mesin membalas, rahasia), §9.6 · Amandemen pemilik 2026-12-04 18:24 (OAuth) · Aturan sync baru 2026-12-04 20:09 (TANPA push GitHub; checkpoint lokal saja, push DEFERRED ke sync final pasca-Rencana 7 + audit).

## Global Constraints

- Jangan pernah menjalankan atau menulis `sudo`, `su`, atau `doas`.
- **TIDAK ADA push GitHub** (aturan sync 2026-12-04 20:09). Semua "push" di rencana lama = DEFERRED.
- Rahasia (api_key, token OAuth, token sumber data): kolom `Encrypted`, tampil hanya tersamar `****`+4 terakhir, TIDAK PERNAH dikembalikan utuh, tidak masuk log/test output.
- **JANGAN mengarang kredensial OAuth.** Parameter preset (client_id, authorize/token URL) hanya dari catatan OSC pemilik di VM — hasil cek 2026-12-04: `~/workspace/goals/ozora-support-center-development/` (GOAL.md + `references/` yang KOSONG) TIDAK memuat parameter apa pun. Jadi semua preset memakai **slot konfigurasi env kosong** (`ULTIWA_OAUTH_<PRESET>_CLIENT_ID|AUTHORIZE_URL|TOKEN_URL|CHAT_URL|SCOPES` di `.env` deploy, diisi pemilik nanti). Preset tanpa konfigurasi → tombol Hubungkan menghasilkan status jelas "belum dikonfigurasi — menunggu pemilik", BUKAN redirect rusak. Status per preset: **claude/codex/antigravity/grok = MENUNGGU PEMILIK** (semua).
- Pemilik consent sendiri di browser; jangan pernah minta token ditempel.
- Semua kirim auto-reply lewat `jalur::kirim_pesan` (aturan jendela 24 jam official berlaku: jendela tertutup → TIDAK kirim, log `lewat` alasan `jendela tertutup`).
- Guard anti-goal §6 berlapis: API nomor sudah menolak auto_reply pada nomor `dipakai_sistem_lama` (Rencana 2); mesin auto-reply JUGA menolak + log.
- Layanan hanya lewat `ultiwa-ctl.sh`/`start-ultiwa.sh`; jangan sentuh DANWA; verifikasi DANWA publik 200 di penutup.
- Test: semua panggilan keluar (AI, OAuth, MCP, HTTP, Kirim, gateway) di-fake via `client::fake`.

## Keputusan yang dicatat

1. **AMENDEMEN OAUTH (perintah pemilik 2026-12-04):** PRD §9.6/§5 semula melarang token OAuth langganan di ULTIWA (hanya via 9Router). Pemilik memerintahkan metode OAuth "seperti DANWA/OSC" ditambahkan di samping OpenAI-compatible. Rute 9Router/OpenAI-compatible TETAP utuh. Addendum bertanggal ditulis di `docs/PRD.md`.
2. **Rumus skor bank (deterministik):** normalisasi = lowercase, trim, collapse whitespace, buang tanda baca di tepi token. Skor = Jaccard atas himpunan token unik: `|A∩B| / |A∪B|` ∈ 0..1 (kedua himpunan kosong → 0). Cocok bila skor ≥ 0.80 DAN (`kata_unit` null/kosong ATAU kata unit muncul sebagai token utuh di teks masuk yang ternormalisasi).
3. **Placeholder tak teratasi:** jawaban bank TIDAK dikirim mentah; entri bank dilewati dan alur lanjut ke AI (alasan dicatat di log `log_autoreply.alasan`). Pilihan ini lebih aman daripada mengirim template mentah ke pelanggan.
4. **Konvensi data live:** placeholder `{{kunci}}` → kunci=`kunci`; `{{produk:x}}` → kunci=`produk:x`; `{{layanan:x}}` → kunci=`layanan:x`. Jenis `mcp`: JSON-RPC `tools/call` ke URL sumber, header Bearer token, `params.name` = kunci, `params.arguments = {"kunci": x}` untuk varian produk:/layanan: dan `{}` untuk kunci polos; nilai diambil dari `result.content[0].text` (atau `result.nilai`). Jenis `http`: `GET <url>?kunci=<kunci>` (Bearer token bila ada), mengharapkan JSON `{"nilai": "..."}`. Sumber dicoba berurutan (aktif, id naik); sumber pertama yang memberi nilai menang.
5. **OAuth PKCE:** preset memakai PKCE bila slot `ULTIWA_OAUTH_<PRESET>_PKCE=1` (bawaan: aktif untuk claude/codex/antigravity/grok). `state` + `code_verifier` disimpan per baris provider (verifier terenkripsi), dibersihkan sesudah callback.
6. **Refresh:** sebelum panggilan AI via provider oauth, bila token kedaluwarsa atau <60 detik lagi → POST refresh. Gagal → `status_koneksi=gagal`, panggilan DIBATALKAN dengan status itu (TIDAK ada fallback diam-diam ke provider lain).
7. **Deteksi model / Tes per metode:** api_key → deteksi = `GET <base>/models`; tes = satu chat completion pendek. oauth → deteksi = tes koneksi (status token + ping minimal ke `chat_url` bila ada; di test di-fake); tes = chat completion memakai access token ke `chat_url` preset bila terdefinisi, selain itu hasil status koneksi.
8. **Handoff:** kata pemicu dari pengaturan JSON `autoreply.kata_handoff` (bawaan `["admin","manusia","cs","orang","diskon","nego"]`), dicocokkan sebagai token utuh pada teks ternormalisasi. Jeda per chat: pengaturan `autoreply.jeda_detik` (bawaan 20), dibandingkan ke `percakapan.terakhir_dibalas_pada`.

---

### Task 1: Skema + model (provider_ai, fungsi_ai, bank_jawaban, sumber_data, serah_terima, log_autoreply, kolom baru)

**Files:**
- Create: `app/database/migrations/0012_01_01_000000_provider_ai.rs`, `0013_01_01_000000_fungsi_ai.rs`, `0014_01_01_000000_bank_sumber.rs`, `0015_01_01_000000_autoreply_log.rs`, `0016_01_01_000000_kolom_tambahan_r4.rs`
- Create: `app/src/models/provider_ai.rs`, `app/src/models/fungsi_ai.rs`, `app/src/models/bank_jawaban.rs`, `app/src/models/sumber_data.rs`, `app/src/models/serah_terima.rs`, `app/src/models/log_autoreply.rs`
- Modify: `app/src/models/mod.rs`, `app/src/models/usaha.rs` (+`gaya_bahasa`), `app/src/models/percakapan.rs` (+`terakhir_dibalas_pada`)

**Interfaces:**
- `provider_ai`: id, nama, metode_auth (`api_key|oauth`), jenis_preset nullable (`claude|codex|antigravity|grok|custom`), base_url nullable, api_key Encrypted nullable, oauth_access/oauth_refresh/oauth_verifier Encrypted nullable, oauth_state nullable, oauth_kedaluwarsa_pada nullable, status_koneksi default `belum`, aktif default true, timestamps.
- `fungsi_ai`: fungsi unik (`balas|siswa|juri|report`), provider_ai_id nullable FK null_on_delete, model nullable.
- `bank_jawaban`: usaha_id FK cascade, pemicu, jawaban, kata_unit nullable, aktif default true.
- `sumber_data`: usaha_id FK cascade, nama, jenis (`mcp|http`), url, token Encrypted nullable, aktif default true.
- `serah_terima`: percakapan_id FK cascade, alasan, kata_pemicu nullable, waktu, diberitahu_pada nullable.
- `log_autoreply`: percakapan_id FK cascade, pesan_id nullable, keputusan (`handoff|bank|ai|lewat`), alasan, skor_bank nullable (real), waktu.

- [x] **Step 1: Tulis migrasi + model** mengikuti pola migrasi 0004–0011 dan model `koneksi_kirim` (Encrypted + `#[serde(skip)]`).
- [x] **Step 2: `cargo test` hijau** (migrasi jalan di refresh_database test).

### Task 2: Preset OAuth + pemanggil AI

**Files:**
- Create: `app/src/ai/mod.rs` (preset dari env + `PresetOAuth`), `app/src/ai/pemanggil.rs`, `app/src/ai/oauth.rs` (mulai/callback/refresh)
- Modify: `app/src/lib.rs`, `app/src/testing.rs` (env preset claude PALSU untuk test: `oauth.contoh.id`)

**Interfaces:**
- `preset(jenis) -> PresetOAuth { terkonfigurasi: bool, client_id, authorize_url, token_url, chat_url, scopes, pkce }` — dibaca dari env `ULTIWA_OAUTH_*`; kosong → `terkonfigurasi=false`.
- `pemanggil_ai::panggil(provider, model, pesan_sistem, pesan_user) -> Result<String, GalatAi>`; `GalatAi { pesan, status_koneksi: Option<String> }`. api_key → `POST {base_url}/chat/completions` Bearer api_key. oauth → segarkan token dulu (Task 2 oauth), lalu `POST preset.chat_url` Bearer access; preset tanpa chat_url → galat jelas.
- `oauth::segarkan_bila_perlu(provider) -> Result<ProviderAi, GalatAi>`: refresh bila kedaluwarsa/<60 dtk; gagal → status `gagal` tersimpan + galat.

- [x] **Step 1: Test gagal dulu** (`app/tests/ai.rs`): panggil api_key (fake chat/completions) → teks balasan; oauth token segar → Bearer access dipakai; oauth kedaluwarsa → refresh (fake token endpoint) lalu panggil; refresh gagal → status provider `gagal` + galat; preset tak terkonfigurasi → galat "menunggu pemilik".
- [x] **Step 2: Implementasi** sampai test hijau.

### Task 3: API Provider AI + Fungsi AI + OAuth flow

**Files:**
- Create: `app/src/http/handlers/provider_ai.rs`, `app/src/http/handlers/fungsi_ai.rs`
- Modify: `app/src/http/handlers/mod.rs`, `app/src/routes/web.rs`

**Interfaces:**
- CRUD `/api/provider-ai` (sesi, envelope; rahasia tersamar `****last4` atau null; `oauth_terkonfigurasi: bool` per preset di respons).
- `POST /api/provider-ai/{id}/deteksi-model`, `POST /api/provider-ai/{id}/tes {model}`.
- `GET /api/provider-ai/{id}/oauth/mulai` → 302 ke authorize URL (PKCE S256) atau 422 "belum dikonfigurasi — menunggu pemilik".
- `GET /auth/provider/{preset}/callback?code&state` (tanpa sesi; state wajib cocok) → tukar kode (fake di test), simpan token terenkripsi, status `terhubung`, redirect ke `/pengaturan-ai?oauth=terhubung`.
- `GET /api/fungsi-ai` (4 fungsi + pilihan saat ini), `PUT /api/fungsi-ai {fungsi, provider_ai_id, model}` (validasi fungsi + provider ada).

- [x] **Step 1: Test gagal dulu** (`app/tests/provider_ai.rs`): CRUD + masking (respons tak memuat plaintext; DB mentah ≠ plaintext); deteksi-model api_key (fake /models); tes chat; mulai oauth preset terkonfigurasi (fake env) → redirect memuat client_id/state/code_challenge; mulai preset tak terkonfigurasi → 422 menunggu pemilik; callback (fake token endpoint) → token terenkripsi tersimpan + status terhubung; fungsi-ai PUT validasi + resolusi provider oauth.
- [x] **Step 2: Implementasi** sampai hijau.

### Task 4: Bank jawaban + mesin kecocokan + sumber data live

**Files:**
- Create: `app/src/bank/mod.rs` (normalisasi, `skor`, `cari_cocok`, `ekstrak_placeholder`, `render`), `app/src/sumber/mod.rs` (`ambil_nilai(sumber, kunci)` mcp/http), `app/src/http/handlers/bank.rs`, `app/src/http/handlers/sumber_data.rs`
- Modify: `app/src/lib.rs`, `app/src/http/handlers/mod.rs`, `app/src/routes/web.rs`

**Interfaces:**
- CRUD `/api/bank?usaha_id=` dan `/api/sumber-data?usaha_id=` (token sumber tersamar).
- `bank::cari_cocok(entri_aktif, teks) -> Option<(entri, skor)>` — skor tertinggi yang lolos ambang+unit.
- `bank::render(jawaban, usaha_id) -> Result<String, Vec<String>>` — Err berisi placeholder yang tak teratasi.

- [x] **Step 1: Test unit murni** di `bank/mod.rs`: skor batas 0.79/0.80, normalisasi (kapital/spasi/tanda baca), aturan unit, render placeholder polos/produk:/layanan:.
- [x] **Step 2: Test integrasi** (`app/tests/bank.rs`): CRUD bank + sumber; resolusi mcp (fake JSON-RPC) + http (fake `{nilai}`); placeholder tak teratasi → render Err.

### Task 5: Mesin auto-reply + `proses_pesan_masuk`

**Files:**
- Create: `app/src/autoreply/mod.rs`
- Modify: `app/src/percakapan/mod.rs` (`proses_masuk_baru` membungkus `impor` + memanggil mesin bila pesan baru, 1-on-1, arah masuk, pengirim ≠ nomor sendiri), `app/src/http/handlers/webhook_kirim.rs`, `app/src/http/handlers/gateway_internal.rs` (memakai `proses_masuk_baru`), `app/src/http/handlers/pengaturan.rs` (+`autoreply.kata_handoff`, `autoreply.jeda_detik` di GET/PATCH)
- Create: `app/src/http/handlers/autoreply.rs` (GET `/api/log-autoreply`, GET `/api/serah-terima`)

**Urutan mesin** (`autoreply::proses(nomor, percakapan, pesan)`):
0. Guard: `!nomor.auto_reply` → lewat; `nomor.dipakai_sistem_lama` → lewat+log; `percakapan.status_bot == "jeda"` → lewat; jeda per chat belum lewat → lewat; teks kosong/media saja → lewat.
1. Handoff: kata pemicu cocok → `status_bot=jeda`, baris `serah_terima`, notifikasi pemilik via `jalur::kirim_pesan` dari nomor yang sama (best-effort), log `handoff`. Tanpa teks balasan.
2. Bank: cocok → render; render gagal → lanjut AI (log alasan di keputusan ai); render OK → `percakapan::balas_teks` verbatim, set `terakhir_dibalas_pada`, log `bank` + skor.
3. AI: fungsi `balas` → `pemanggil_ai::panggil` dengan prompt sistem per usaha (`usaha.gaya_bahasa` atau bawaan) + konteks 10 pesan terakhir → `balas_teks`, log `ai`. Jendela official tertutup / galat kirim → log `lewat` alasan `jendela tertutup`/galat, tanpa kirim.

- [x] **Step 1: Test integrasi gagal dulu** (`app/tests/autoreply.rs`, semua HTTP di-fake): handoff → jeda+record+notify pemilik; bank hit → kirim verbatim; bank placeholder gagal → AI; bank miss → AI kirim; jeda guard; sistem-lama guard (log lewat, nol kirim); auto_reply mati; official jendela tertutup → nol kirim + log.
- [x] **Step 2: Implementasi** sampai hijau; webhook/gateway/sinkron memakai jalur proses yang sama.

### Task 6: Panel — Pengaturan AI, Bank Jawaban, Log Auto-reply, Serah Terima

**Files:**
- Create: `panel/src/routes/_app/pengaturan-ai.tsx`, `panel/src/routes/_app/bank.tsx`, `panel/src/routes/_app/log-autoreply.tsx`, `panel/src/routes/_app/serah-terima.tsx`
- Modify: `panel/src/config/menu.ts`, `panel/src/routes/_app/pengaturan/ultiwa.tsx` (kata handoff + jeda), route tree (regenerasi TanStack)
- Test panel yang didukung harness (vitest) untuk helper murni bila ditambah.

- [x] **Step 1: Halaman Pengaturan AI**: kartu provider (metode, preset, status koneksi, rahasia tersamar), form tambah/edit per metode, tombol Deteksi model/Tes/Hubungkan OAuth (status "belum dikonfigurasi — menunggu pemilik" bila preset kosong), pemilih provider+model per fungsi.
- [x] **Step 2: Halaman Bank Jawaban**: CRUD per usaha + seksi Sumber Data + bantuan placeholder; **Log Auto-reply** (filter keputusan); **Serah Terima** (daftar handoff menunggu).
- [x] **Step 3: `pnpm build` + test panel hijau.**

### Task 7: Deploy + verifikasi live

- [x] **Step 1: Suite penuh hijau**: cargo, panel, gateway (tak disentuh, tetap jalan).
- [x] **Step 2: Build musl** (`scripts/build-linux.sh`), salin ke deploy, `./bin/ultiwa migrate`, `ultiwa-ctl.sh restart web worker scheduler` (gateway tidak perlu restart).
- [x] **Step 3: Verifikasi live**: `/up` 200; API baru tanpa sesi → 401 (`/api/provider-ai`, `/api/bank`, `/api/sumber-data`, `/api/log-autoreply`, `/api/serah-terima`, `/api/fungsi-ai`); halaman SPA baru 200; DANWA publik 200.
- [x] **Step 4: Catatan lokal** (daftar file berubah per task untuk rekonstruksi commit final; push DEFERRED).

## Review Focus

1. Rahasia tidak pernah tampil utuh di API/log/test; DB mentah ≠ plaintext. Task 1 & 3.
2. Nomor `dipakai_sistem_lama` tidak pernah dibalas mesin (guard API + guard mesin). Task 5.
3. Jendela 24 jam official tertutup → tidak ada kirim, ada log. Task 5.
4. Refresh OAuth gagal → status `gagal`, panggilan batal, tanpa fallback diam-diam. Task 2.
5. Preset OAuth tanpa konfigurasi → pesan "menunggu pemilik", bukan redirect rusak; tidak ada kredensial karangan di kode. Task 2 & 3.
6. Placeholder tak teratasi → bank dilewati ke AI, template mentah tidak pernah terkirim. Task 4 & 5.
