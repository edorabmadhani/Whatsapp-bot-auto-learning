# Preset OAuth Langganan — Parameter Terverifikasi & Sumbernya

Paket "OAuth Nyata" (2026-12-04). Setiap preset memakai client PUBLIK
(PKCE, tanpa secret) milik aplikasi CLI resmi vendor, sama seperti yang
dipakai Claude Code / Codex CLI / Grok CLI / Antigravity. Nilai bawaan
hidup di `app/src/ai/mod.rs` (`bawaan()`); slot env
`ULTIWA_OAUTH_<PRESET>_*` di `.env` deploy tetap menjadi override.
Client secret TIDAK PERNAH disimpan di repo.

Semua preset memakai varian **kode manual**: tidak satu pun client
publik di bawah ini menerima redirect callback HTTPS ke server ULTIWA —
mereka hanya menerima halaman tampil-kode vendor atau redirect
localhost CLI. Jadi: pemilik klik Hubungkan → setujui di vendor →
salin KODE otorisasi → tempel di panel → panel menukar kode → token
tersimpan terenkripsi. Yang ditempel selalu KODE, tidak pernah token.

## claude → "Claude" (varian manual: halaman tampil-kode)

| Parameter | Nilai |
|---|---|
| client_id | `9d1c250a-e61b-44d9-88ed-5944d1962f5e` |
| authorize | `https://claude.ai/oauth/authorize` (+ `code=true`) |
| token | `https://console.anthropic.com/v1/oauth/token` (body JSON, wajib ikut `state`) |
| redirect_uri | `https://console.anthropic.com/oauth/code/callback` |
| scopes | `user:profile user:inference` |
| PKCE | S256 |

Halaman redirect adalah halaman resmi Anthropic yang MENAMPILKAN kode
dalam format `kode#state`; pemilik menyalin teks itu utuh ke panel.
Penukaran Anthropic memakai body JSON (bukan form) dan menyertakan
`state`. Endpoint chat Anthropic (`/v1/messages`) bukan format
OpenAI-compatible, jadi `chat_url` bawaan dikosongkan.

**Transport chat (sejak perbaikan audit Juri OAuth, 2026-12-05):**
kapabilitas chat dimodelkan sebagai enum `TransportChat`
(`OpenAiCompat | Anthropic | CodexResponses | GeminiInternal | Tidak`)
di registry preset, bukan dari ada/tidaknya `chat_url`. Preset Claude
memakai transport native **Anthropic**: `POST https://api.anthropic.com/v1/messages`
(override env `ULTIWA_OAUTH_CLAUDE_MESSAGES_URL`) dengan header
`Authorization: Bearer` (tanpa `x-api-key`), `anthropic-version: 2023-06-01`,
`anthropic-beta: oauth-2025-04-20,claude-code-20250219`; system berupa
array blok dengan blok pertama prefix identitas Claude Code dan prompt
ULTIWA sebagai blok kedua; balasan digabung dari blok `text` saja.
Siklus token: refresh pra-penerbangan <120 detik (single-flight per
akun), 401 → satu retry refresh paksa, `invalid_grant` → akun
terdegradasi dan fallback lintas provider mengambil alih. Tes koneksi
preset Claude sekarang memanggil chat sungguhan. Codex
(`CodexResponses`) dan Antigravity (`GeminiInternal`) terdaftar di
enum tetapi adapternya Gelombang 2 — panel menandainya "belum bisa
chat" dan penugasan Fungsi AI ke preset itu ditolak saat simpan;
kegagalan transport memicu fallback lintas provider (kelas galat
`TransportTidakDidukung`) dengan auto-heal penugasan fungsi.

Sumber:
- CLIProxyAPI (Go, pkg.go.dev `router-for-me/CLIProxyAPI/v6/internal/auth/claude`):
  konstanta AuthURL/TokenURL/ClientID identik.
- DeepWiki `grll/claude-code-login` (GitHub Action login Claude Code):
  tabel OAUTH_AUTHORIZE_URL/OAUTH_TOKEN_URL/CLIENT_ID/REDIRECT_URI identik.
- Gist "Claude OAuth Token Generator" (max-lt): konstanta + SCOPES
  `org:create_api_key user:profile user:inference` (ULTIWA meminta subset
  `user:profile user:inference` yang cukup untuk inferensi).
- pi-claude-oauth (pi.dev) mencatat generasi endpoint yang lebih baru
  (`platform.claude.com`) untuk Claude Code 2.1.x dengan client_id yang
  sama; ULTIWA memakai endpoint klasik `claude.ai`/`console.anthropic.com`
  yang terbukti dipakai banyak client dan masih aktif.

## codex → "ChatGPT" (varian manual: salin kode dari bilah alamat)

| Parameter | Nilai |
|---|---|
| client_id | `app_EMoamEEZ73f0CkXaXp7hrann` |
| authorize | `https://auth.openai.com/oauth/authorize` (+ `id_token_add_organizations=true`, `codex_cli_simplified_flow=true`, `originator=ultiwa`) |
| token | `https://auth.openai.com/oauth/token` (form) |
| redirect_uri | `http://localhost:1455/auth/callback` |
| scopes | `openid profile email offline_access` |
| PKCE | S256 |

Client Codex hanya mengizinkan redirect loopback port 1455 (daftar
allow-list Hydra OpenAI). Di server, halaman localhost tidak termuat;
pemilik menyalin nilai `code=…` dari bilah alamat lalu menempelnya
(kode polos atau URL callback utuh — panel menguraikan keduanya).
Inferensi ChatGPT memakai Responses API (`chatgpt.com/backend-api/codex/responses`),
bukan chat-completions, jadi `chat_url` bawaan dikosongkan — Tes
koneksi memeriksa status/refresh token.

Sumber:
- Riset sumber-terbuka atas `openai/codex` rust-v0.166.0 + pi
  (git.outfoxxed.me/kosslan/bubble, `research/08-openai-direct.md`):
  client_id, issuer, authorize/token, redirect 1455, scopes, PKCE S256,
  parameter tambahan — semua identik.
- `car_auth` codex.rs (docs.rs): konstanta CODEX_CLIENT_ID /
  CODEX_REDIRECT_URI / CODEX_SCOPE identik.

## grok → "X (Grok)" (varian manual: salin kode dari bilah alamat)

| Parameter | Nilai |
|---|---|
| client_id | `b1a00492-073a-47ea-816f-4c329264a828` |
| authorize | `https://auth.x.ai/oauth2/authorize` |
| token | `https://auth.x.ai/oauth2/token` (form; auth method `none` didukung) |
| redirect_uri | `http://127.0.0.1:56121/callback` |
| scopes | `openid profile email offline_access grok-cli:access api:access` |
| PKCE | S256 |
| chat_url | `https://cli-chat-proxy.grok.com/v1/chat/completions` (proxy CLI resmi, OpenAI-compatible) |

Sumber:
- Dokumen discovery RESMI xAI, diambil langsung 2026-12-04 dari
  `https://auth.x.ai/.well-known/openid-configuration`:
  authorization_endpoint, token_endpoint, code_challenge_methods [S256],
  token_endpoint_auth_methods termasuk `none`, scopes_supported memuat
  `grok-cli:access` dan `api:access`.
- CLIProxyAPI (pkg.go.dev `router-for-me/CLIProxyAPI/v8/internal/auth/xai`):
  ClientID, Scope, Issuer, CLIChatProxyBaseURL `https://cli-chat-proxy.grok.com/v1` identik.
- grok-oauth-mcp (glama.ai): client_id sama, redirect
  `http://127.0.0.1:56121/callback`, dan mendukung penukaran kode tempel
  (`auth_exchange_code`) — membuktikan varian manual diterima client ini.

## antigravity → "Antigravity" (varian manual + client_secret dari env)

| Parameter | Nilai |
|---|---|
| client_id | `1071006060591-tmhssin2h21lcre235vtolojh4g403ep.apps.googleusercontent.com` |
| authorize | `https://accounts.google.com/o/oauth2/v2/auth` (+ `access_type=offline`, `prompt=consent`) |
| token | `https://oauth2.googleapis.com/token` (form, MEWAJIBKAN client_secret) |
| redirect_uri | `http://localhost:51121/callback` |
| scopes | `openid email profile https://www.googleapis.com/auth/cloud-platform https://www.googleapis.com/auth/userinfo.email https://www.googleapis.com/auth/userinfo.profile https://www.googleapis.com/auth/cclog https://www.googleapis.com/auth/experimentsandconfigs` |
| PKCE | S256 |

Client ini adalah client desktop Google yang sama dengan yang tertanam
di Antigravity/Gemini CLI. Token endpoint Google mewajibkan
`client_secret` untuk client ini; secret TIDAK ditulis di repo — ia
hanya diisi pemilik di `.env` deploy sebagai
`ULTIWA_OAUTH_ANTIGRAVITY_CLIENT_SECRET`. Tanpa itu preset tampil
nonaktif dengan alasan jujur "menunggu kredensial client dari pemilik".
API Antigravity (`cloudcode-pa.googleapis.com`, format Gemini
v1internal) bukan OpenAI-compatible, jadi `chat_url` bawaan
dikosongkan — Tes koneksi memeriksa status/refresh token.

Sumber:
- pando (pkg.go.dev `digiogithub/pando/internal/oauth/antigravity`):
  GoogleClientID, GoogleTokenURL, daftar DefaultScopes identik.
- Paket npm `@bitkyc08/opencodex` (app.unpkg.com, `src/oauth/google-antigravity.ts`):
  CLIENT_ID sama, AUTH_ENDPOINT/TOKEN_ENDPOINT sama, callback port 51121.
- DeepWiki `vbgate/opencode-mystatus` (Google Cloud Integration):
  client_id + token refresh URL identik.

## Deteksi model & cek akun (Audit #3, F-OAUTH-1/F-OAUTH-2)

**Deteksi model** (`POST /api/provider-ai/{id}/deteksi-model`, semua
preset OAuth): backend langganan tidak menyediakan `GET /models`
OpenAI-style (chat_url Claude/ChatGPT kosong by design), jadi:

- **Grok — live:** proxy CLI xAI menjawab `GET
  https://cli-chat-proxy.grok.com/v1/models` dengan token langganan;
  hasilnya dipakai langsung (respons `sumber: "live"`). Bila endpoint
  live gagal/kosong, jatuh ke daftar kurasi Grok (`sumber: "kurasi"`).
- **Claude / ChatGPT / Antigravity — kurasi:** daftar bawaan di
  `ai::model_kurasi` (respons `sumber: "kurasi"`). Hasil deteksi
  mengisi pilihan model di Tes dan di Fungsi AI
  (balas/siswa/juri/report) lewat datalist panel.

## Fallback model otomatis (permintaan pemilik 2026-12-05)

Semua panggilan AI berbasis fungsi (`panggil_fungsi`: balas, siswa,
juri, report, sinonim, ekstrak) memakai fallback model: bila model
yang diatur gagal di **tingkat model** — HTTP 410/404, atau badan
galat yang menandai model tidak dikenal/dipensiunkan — pemanggil
mencoba model berikutnya dari **daftar model tersimpan** provider
(`provider_ai.daftar_model`, hasil Deteksi model terakhir) secara
berurutan, maks **5 percobaan** total. Aturan mainnya:

- Model yang berhasil **memulihkan fungsi**: baris `fungsi_ai`
  diperbarui ke model itu, dan pergantiannya dicatat di Log Error
  (level `peringatan`, sumber `ai`, konteks berisi fungsi +
  model_gagal + model_pengganti). Panel Fungsi AI menampilkan model
  baru karena memang itu nilai tersimpannya.
- **Tidak ada fallback** untuk: 401/403 / refresh OAuth gagal
  (masalah kredensial), 429 (batas laju — model lain tidak dibakar),
  provider tak terjangkau, dan galat konfigurasi. Galat 5xx hanya
  mengulangi model yang sama satu kali.
- Bila semua kandidat gagal, galatnya jujur menyebut jumlah dan nama
  model yang dicoba.
- Tombol **Tes** provider sengaja TIDAK memakai fallback
  (`panggil` satu percobaan): menguji model tertentu harus apa
  adanya.

## Daftar model kurasi (diperluas 2026-12-04 malam)

Permintaan pemilik setelah uji live ("Model claude kok cuma itu ya?
harusnya kan ada banyak"): daftar kurasi sekarang memuat **katalog
penuh yang saat ini dilayani** menurut dokumentasi model RESMI tiap
vendor, dicek 2026-12-04. Daftar kurasi adalah MENU, bukan jaminan —
model yang tidak tercakup tier langganan pemilik akan gagal saat
Tes/pemakaian dengan galat vendor apa adanya (panel menampilkannya).

- **Claude — 19 model.** Sumber: Anthropic, *Models overview*
  (https://platform.claude.com/docs/en/about-claude/models/overview)
  + *Model deprecations*
  (https://platform.claude.com/docs/en/about-claude/model-deprecations),
  diakses 2026-12-04: `claude-fable-5-2, claude-mythos-5-2,
  claude-opus-5-5, claude-sonnet-5-5, claude-haiku-5-5,
  claude-fable-5-1, claude-mythos-5-1, claude-fable-5,
  claude-mythos-5, claude-opus-5, claude-sonnet-5, claude-opus-4-8,
  claude-opus-4-7, claude-opus-4-6, claude-sonnet-4-6,
  claude-opus-4-5-20251101, claude-opus-4-5, claude-haiku-4-5,
  claude-haiku-4-5-20251001`. Semua berstatus Active di tabel resmi,
  kecuali Opus 4.5 (Deprecated 2026-11-23, masih dilayani s/d
  2027-01-22). **Sengaja TIDAK dimasukkan** karena sudah Retired di
  tabel yang sama: Sonnet 4.5 (kedua bentuk ID, retired 2026-11-30),
  Opus 4.1, Opus 4, Sonnet 4, dan seluruh keluarga 3.x (3.7/3.5/3
  retired Feb–Apr 2026) — daftar lama memuat tiga di antaranya
  (claude-sonnet-4-5, claude-opus-4-1, claude-sonnet-4), kini dibuang.
- **ChatGPT/Codex — 6 model.** Sumber: OpenAI, halaman model resmi
  Codex (https://developers.openai.com/codex/models), jajaran
  produksi saat ini per 2026-12-04: `gpt-5.5, gpt-5.5-pro, gpt-5.4,
  gpt-5.4-mini, gpt-5.3-codex, gpt-5.3-codex-spark`. Keluarga
  5.1/5.2-Codex sudah deprecated/shut down → tidak dimasukkan.
- **Antigravity — 16 model.** Sumber: Google Antigravity, *Choose a
  model* (https://antigravity.google/docs/models) + tabel
  "Supported models" Enterprise (identifier CLI/API resmi), snapshot
  2026-12-01/04: `gemini-4-neon, gemini-4-carbon, gemini-4-hydrogen,
  gemini-4-argon, gemini-3.8-flash, gemini-3.7-flash,
  gemini-3.6-flash, gemini-3.1-pro-preview`, plus Claude per level
  thinking `claude-sonnet-5-5-{low,medium,high,max}` dan
  `claude-opus-5-5-{low,medium,high,max}`. `gemini-pro-orchestrator`
  tidak dimasukkan: Orchestrator adalah mode planner+executor, bukan
  model yang bisa dipanggil langsung.
- **Grok — 8 model (cadangan).** Sumber: xAI, *Models*
  (https://docs.x.ai/docs/models): `grok-4.7, grok-4.6, grok-4.5,
  grok-4.3, grok-4.20-0309-reasoning, grok-4.20-0309-non-reasoning,
  grok-4.20-multi-agent-0309, grok-build-0.1`. Endpoint live tetap
  didahulukan; `grok-4`/`grok-code-fast-1` lama sudah retired
  (2026-05-15) → dibuang dari cadangan.

**Cek akun** (`POST /api/provider-ai/{id}/cek-akun`): token disegarkan
dulu bila <60 detik dari kedaluwarsa, lalu identitas diambil dari:
Claude → `GET https://api.anthropic.com/api/oauth/profile` (scope
`user:profile`; email/nama dari objek `account`); Grok → userinfo OIDC
`https://auth.x.ai/oauth2/userinfo` (dari discovery resmi auth.x.ai);
Antigravity → userinfo Google
`https://www.googleapis.com/oauth2/v3/userinfo` (host
openidconnect.googleapis.com terbukti timeout lewat egress proxy VM
pada uji live Audit #3); ChatGPT → klaim
`id_token` dari balasan token (disimpan terenkripsi di kolom
`oauth_id_token`; cadangan: klaim access token). Email/nama +
`terakhir_cek_pada` dipersistensikan di baris provider; kegagalan
mengubah status menjadi `gagal` dengan alasan. URL profil bisa ditimpa
per preset lewat env `ULTIWA_OAUTH_<PRESET>_PROFIL_URL`.

**Refresh paksa** (`POST /api/provider-ai/{id}/refresh-akun`): menukar
refresh token saat itu juga; sukses memperbarui access/refresh token,
kedaluwarsa, dan status `terhubung`; gagal → status `gagal` + pesan
alasan vendor (tanpa sukses palsu). Cek akun dan refresh tercatat di
tabel `jejak_provider` (pola jejak audit yang sama dengan jejak_mcp).

## Perilaku lifecycle (semua preset)

- `mulai` membangun authorize URL dengan client_id asli + PKCE S256 +
  `state` acak; state+verifier disimpan (verifier terenkripsi).
- Callback server (`/auth/provider/{preset}/callback`) tetap ada untuk
  preset tanpa redirect_uri terdaftar (override env) — state wajib cocok.
- Penukaran kode manual: `POST /api/provider-ai/{id}/oauth/kode`
  (wajib login). State yang terbawa tempelan (`kode#state` / URL)
  diverifikasi; kode terikat PKCE verifier tersimpan.
- Token (access+refresh) tersimpan TERENKRIPSI; API hanya menampilkan
  samaran. Refresh otomatis sebelum panggilan AI; refresh gagal →
  status `gagal`. Putuskan: `POST /api/provider-ai/{id}/oauth/putuskan`.
