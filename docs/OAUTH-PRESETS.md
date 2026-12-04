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
OpenAI-compatible, jadi `chat_url` bawaan dikosongkan — Tes koneksi
preset ini memeriksa status/refresh token, bukan chat.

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
  `ai::model_kurasi` (respons `sumber: "kurasi"`), keluarga model yang
  bisa dipilih akun langganan lewat CLI resmi vendor per 2026-12-04:
  Claude `claude-opus-4-5, claude-sonnet-4-5, claude-haiku-4-5,
  claude-opus-4-1, claude-sonnet-4`; ChatGPT/Codex `gpt-5.1-codex,
  gpt-5.1-codex-mini, gpt-5.1, gpt-5-codex, gpt-5`; Antigravity
  `gemini-3-pro, gemini-2.5-pro, gemini-2.5-flash, claude-sonnet-4-5,
  claude-opus-4-5`; cadangan Grok `grok-4, grok-4-fast,
  grok-code-fast-1`. Hasil deteksi mengisi pilihan model di Tes dan di
  Fungsi AI (balas/siswa/juri/report) lewat datalist panel.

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
