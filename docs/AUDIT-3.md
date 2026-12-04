# Audit #3 — CRUD, Fungsi, Sinkronisasi Backend↔Frontend ULTIWA

Tanggal: 4 Desember 2026 · Auditor: agen audit independen (bukan worker
pembangun Rencana 2–7) · Perintah pemilik 2026-12-04 22:07 WIB: "cek dan
audit ulang untuk CRUD (backend dan UI), fungsi setiap modul dan
sinkronisasi antara backend dan frontend". Berbeda dari Audit #2, auditor
MEMPERBAIKI setiap cacat asli yang ditemukan, menguji ulang, redeploy,
dan push. Ditambah dua temuan wajib dari pemakaian langsung pemilik
(F-OAUTH-1, F-OAUTH-2, 22:27 WIB) dan satu tambahan UI atas permintaan
pemilik (pencarian daftar model, 22:41 WIB).

Metode: suite otomatis penuh diulang dari pohon akhir; sweep CRUD
terskrip terhadap binary live lokal (127.0.0.1:9010) dengan sesi
terauntentikasi asli (skrip + keluaran disimpan di goal hidden_files:
`audit3-sweep.py`, `audit3-mcp-live.py`, `audit3-bersih.py`); uji MCP
live dengan token asli; inspeksi kode panel per halaman; diff payload
live vs tipe TypeScript.

## 1. Suite otomatis (hasil akhir, setelah semua perbaikan)

| Suite | Hasil |
|-------|-------|
| `cargo test` (semua target) | **157 lolos, 0 gagal** (Audit #2: 145; +12 test baru audit ini) |
| Panel `tsc --noEmit` | bersih, exit 0 |
| Panel lint (oxlint) | **0 error**, 27 warning (26 bawaan template + 1 pola lama) |
| Panel `vitest run` | **94/94 lolos** |
| Panel `vite build` | sukses (aset terbit ke `app/public`, routeTree ter-regenerasi) |
| Gateway `node --test "gateway/test/*.test.js"` | **15/15 lolos** |

## 2. Pintu darurat `masuk:tautan` — CACAT DIPERBAIKI (F-TAUTAN-1, Mayor)

**Gejala:** tautan darurat selalu 403, publik maupun lokal.

**Akar masalah (terbukti di kode framework + reproduksi live):**
`masuk:tautan` menandatangani URL terhadap origin APP_URL
(`https://chat.ozolab.id`). Validasi `has_valid_signature()` merekonstruksi
origin dari request yang tiba. Aplikasi tidak pernah memanggil
`trust_proxies`, jadi kernel framework MEMBUANG header `X-Forwarded-*`
dari cloudflared; request terlihat sebagai `http://…` → tanda tangan tidak
pernah cocok. Test lama lolos karena harness test membangun URL absolut
dari APP_URL (origin-form asli server tidak terwakili).

**Perbaikan (env/config-driven, tanpa host hardcoded):** kolom konfigurasi
baru `TRUSTED_PROXIES` (bawaan `127.0.0.1,::1` — binary selalu di belakang
proxy loopback: cloudflared di VM, nginx di VPS) diteruskan ke
`middleware.try_trust_proxies(...)` di `app.rs`; nilai tidak valid jatuh
kembali ke loopback. Test regresi baru
`tautan_valid_lewat_proxy_loopback` memakai URL origin-form lokal +
header forward seperti cloudflared — GAGAL tanpa perbaikan, LOLOS dengan
perbaikan (keduanya diverifikasi auditor).

**Verifikasi live setelah redeploy:** tautan publik → **302** ke `/`,
`/api/auth/saya` → 200 superadmin; pemakaian ulang tautan yang sama →
**403** (sekali pakai utuh). Sesi dari tautan inilah yang dipakai untuk
seluruh sweep di bawah.

## 3. F-OAUTH-1 — Deteksi model provider OAuth (temuan pemilik, DIPERBAIKI)

Sebelumnya deteksi model OAuth mengembalikan daftar KOSONG
(`model: []`) — pemilik: "Deteksi modelnya belum bisa". Perbaikan di
endpoint yang sama (`POST /api/provider-ai/{id}/deteksi-model`, respons
menambah field `sumber`):

- **Grok → live:** `GET <dasar proxy CLI>/models` dengan token langganan;
  gagal/kosong → jatuh ke kurasi.
- **Claude / ChatGPT / Antigravity → kurasi:** daftar bawaan per preset di
  `ai::model_kurasi` (backend langganan memang tidak menyediakan
  `GET /models`; sumber + tanggal didokumentasikan di
  `docs/OAUTH-PRESETS.md`).
- Provider api_key tidak berubah (live `GET /models`).
- Panel: hasil deteksi mengisi datalist kolom model Tes + pemilih model
  Fungsi AI (balas/siswa/juri/report) — fungsi kini bisa memilih model
  hasil deteksi, bukan hanya mengetik bebas.

Test baru: `deteksi_model_oauth_kurasi_claude`,
`deteksi_model_oauth_live_grok`. **Live:** deteksi pada provider Claude
dan Antigravity milik pemilik → 200, `sumber: "kurasi"`, 5 model.

## 4. F-OAUTH-2 — Cek akun + Refresh token (temuan pemilik, DIBANGUN)

Sebelumnya tidak ada cara memeriksa akun OAuth yang terhubung.
Baru (backend + panel + migrasi 0020/0021):

- `POST /api/provider-ai/{id}/cek-akun`: token disegarkan dulu bila
  <60 detik dari kedaluwarsa, lalu identitas diambil dari vendor —
  Claude: `GET api.anthropic.com/api/oauth/profile` (scope user:profile);
  Grok: userinfo OIDC auth.x.ai; Antigravity: userinfo Google;
  ChatGPT: klaim `id_token` (kini disimpan terenkripsi, kolom
  `oauth_id_token`). Email/nama + `terakhir_cek_pada` dipersistensikan
  (kolom `akun_email`, `akun_nama`, `terakhir_cek_pada`) dan tampil di
  panel. URL profil dapat ditimpa via env `ULTIWA_OAUTH_<PRESET>_PROFIL_URL`.
- `POST /api/provider-ai/{id}/refresh-akun`: refresh PAKSA; sukses
  memperbarui token/kedaluwarsa/status; gagal → status `gagal` + alasan
  vendor di UI (tanpa sukses palsu, tanpa hang).
- Keduanya tercatat di tabel `jejak_provider` (pola jejak audit yang sama
  dengan `jejak_mcp`: aktor email pemilik, aksi, hasil, keterangan).
- Panel: tombol **Cek akun** dan **Refresh token** per provider OAuth
  dengan state memuat per aksi + toast sukses/gagal jujur; baris provider
  menampilkan akun + waktu cek terakhir.

Test baru: `cek_akun_claude_dari_profil`, `cek_akun_codex_dari_id_token`,
`cek_akun_gagal_menandai_gagal`, `refresh_akun_paksa_sukses_dan_gagal`.

**Live (akun pemilik yang sudah terhubung oleh pemilik sendiri):**
- Claude → cek akun **200**: email `edo.rabmadhani@gmail.com`, nama
  "Edo", sumber profil, status terhubung.
- Antigravity → cek pertama **422 jujur**: host
  `openidconnect.googleapis.com` timeout lewat egress proxy VM (dibuktikan
  dengan curl: 000/20 dtk, sementara `www.googleapis.com` menjawab).
  Bawaan diganti ke `https://www.googleapis.com/oauth2/v3/userinfo`
  (endpoint userinfo Google yang sama sahnya) → cek ulang **200**: email
  pemilik, nama "Edo Rabmadhani", status kembali **terhubung**.
- Refresh paksa live TIDAK dijalankan pada token asli pemilik (rotasi
  refresh token adalah hak pemilik); mesinnya terbukti oleh test fake +
  jalur refresh otomatis yang sama dipakai deteksi/cek di atas.

## 5. Tambahan UI permintaan pemilik — pencarian daftar model (bukan cacat)

Kotak pencarian filter substring case-insensitive (komponen
`DaftarModel`, gaya komponen panel yang ada) di: (1) daftar model hasil
Deteksi per provider — klik chip mengisi model tes; (2) pemilih model
Fungsi AI per fungsi bila providernya punya model terdeteksi. Tanpa
perubahan backend. Panel tsc/lint/vitest/build tetap hijau.

## 6. Matriks CRUD per modul (backend / UI)

Sweep live 42 operasi: **42/42 OK** (create→read→update→delete +
validasi + baca-ulang setelah hapus, per modul yang berlaku). Semua data
sweep sintetis `AUDIT3-*` dan sudah dibersihkan (0 baris AUDIT3 aktif
tersisa di DB live, diverifikasi SQL).

| Modul | C | R | U | D | Catatan |
|-------|---|---|---|---|---------|
| Usaha | ✓/✓ | ✓/✓ | ✓/✓ | ✓/✓ | Hapus = nonaktif; UI kini pakai dialog konfirmasi (F-UI-1) |
| Nomor official | —/— | ✓/✓ | ✓/✓ | —/— | Create memang bukan POST panel: nomor lahir dari koneksi Kirim (`GET /v1/me`) per PRD §3; UI mengelolanya lewat Pengaturan Kirim + PATCH nomor |
| Nomor unofficial | ✓/✓ | ✓/✓ | ✓/✓ | ✓/✓ | POST mulai (QR/kode), status, kode pairing, DELETE putuskan (konfirmasi `window.confirm` sudah ada) |
| Percakapan | — | ✓/✓ | ✓/✓ | — | Balas + balas-template = aksi kirim terkonfirmasi; tidak ada create/delete per desain inbox |
| Template | ✓/✓ | ✓/✓ | ✓/✓ | ✓/✓ | **UI BARU (F-TPL-2)**: sebelumnya backend lengkap tapi panel tidak punya halaman kelola template sama sekali — template hanya bisa dibaca dari Percakapan |
| Bank Jawaban | ✓/✓ | ✓/✓ | ✓/— | ✓/✓ | Backend PATCH ada; UI belum punya edit entri (F-UI-2, minor, belum diperbaiki — lihat §9) |
| Sumber Data | ✓/✓ | ✓/✓ | ✓/— | ✓/✓ | Sama dengan Bank (satu halaman) |
| Provider AI + OAuth | ✓/✓ | ✓/✓ | ✓/✓ | ✓/✓ | + deteksi model (F-OAUTH-1), cek akun + refresh (F-OAUTH-2), putuskan OAuth kini berkonfirmasi |
| Fungsi AI | — | ✓/✓ | ✓/✓ | — | PUT tunggal per fungsi; model kini bisa dipilih dari hasil deteksi |
| Latihan & Ujian | ✓/✓ | ✓/✓ | — | — | Usulan bank: setujui/tolak ✓/✓; sesi tidak bisa diubah/dihapus per desain |
| Grup | — | ✓/✓ | ✓/✓ | — | Sinkron dari gateway; PATCH direkam/jam/template/gaya/usaha |
| Report | ✓/✓ | ✓/✓ | ✓/✓ | — | Buat manual + setujui/tolak/buat-ulang; hapus tidak ada per desain draft-first |
| Ringkasan | — | ✓/✓ | — | — | Baca saja; angka cocok dengan DB (§7) |
| Token MCP | ✓/✓ | ✓/✓ | — | ✓/✓ | Cabut = DELETE dengan dialog konfirmasi (sudah ada) |
| Pengaturan ULTIWA | — | ✓/✓ | ✓/✓ | — | Mode jalur/usaha, nomor pemilik, jeda/kata handoff; koneksi Kirim C/D ✓/✓ (hapus kini berkonfirmasi) |

## 7. Fungsi end-to-end

- **Suite fungsi (fake) hijau semua:** webhook Kirim → inbox → balas +
  jendela 24 jam/template (`webhook_kirim`, `percakapan`, `kirim`,
  `sinkron`); gateway unofficial → inbox → kirim (`gateway`); auto-reply
  handoff/bank ≥80%/AI/delay/guard sistem-lama (`autoreply` 8 test);
  latihan siswa→juri→usulan→bank (`latihan` 7); grup → report draf →
  setujui → satu kali posting (`report` 8, `grup` 6). Semua dihitung dalam
  157 test cargo di §1.
- **MCP live dengan token ASLI (menutup catatan N-4 Audit #2):** token
  `baca` + `baca+ubah` dibuat lewat API panel → initialize 200 →
  tools/list tepat **18 tool** → `ringkasan` + `daftar_usaha` ok →
  token baca memanggil `jeda_bot` ditolak **-32001** → `kirim_balasan`
  tanpa alasan ditolak → `tambah_bank` dengan token ubah + alasan ok →
  baris `jejak_mcp` tercatat (ok dan gagal) → kedua token dicabut →
  sesudah cabut **401**. 11/11 pemeriksaan lolos (skrip
  `audit3-mcp-live.py`).
- **Ringkasan vs data:** payload `/api/ringkasan` dibandingkan query SQL
  read-only ke DB live (pesan masuk hari ini, log_autoreply per
  keputusan, nomor, report menunggu) — **cocok persis** (semua 0: belum
  ada nomor terpasang/pesan nyata; konsistensi bentuk terverifikasi).

## 8. Sinkronisasi backend ↔ frontend

- Setiap pemanggilan `minta()`/fetch di `panel/src` dienumerasi dan
  dipetakan ke route nyata di `routes/web.rs` (method + path): **semua
  cocok**, termasuk dua endpoint baru audit ini. Tidak ada halaman _app
  yang memakai adapter mock/data contoh; tidak ada tombol tanpa aksi.
- Diff payload live vs tipe TS (`ultiwa-api.ts`) untuk 6 representasi
  (ProviderAi, Usaha, FungsiAi, SetelanUltiwa, Ringkasan.hari_ini,
  TokenMcp): **selisih kosong dua arah** — tidak ada field UI yang tidak
  dikirim backend, tidak ada field backend yang salah nama di TS.
- Error validasi backend muncul di UI: semua mutasi halaman memakai
  pola try/catch + `toast.error(pesan backend)` (dihitung per halaman:
  bank 4, grup 4, latihan 4, nomor 5, pengaturan-ai 10, usaha 4,
  kunci-api 4, percakapan 3, report 3, pengaturan/ultiwa 4). Tidak ada
  catch diam-diam pada mutasi.
- Duplikasi kosmetik (bukan cacat): `pengaturan/ultiwa.tsx` membawa
  salinan lokal helper `minta` yang identik perilakunya dengan
  `lib/ultiwa-api.ts`.

## 9. Temuan lain + perbaikan

- **F-TPL-1 (Minor, backend, DIPERBAIKI):** nama template yang sudah
  dinonaktifkan tidak bisa dipakai ulang selamanya — cek duplikat handler
  menghitung baris nonaktif DAN indeks unik DB `(usaha_id, nama, bahasa)`
  ikut menghitungnya (buat ulang → 422, lalu 500). Perbaikan: cek handler
  hanya menghitung baris aktif + migrasi **0022** mengubah indeks menjadi
  unik PARSIAL `WHERE aktif = 1`. Test regresi
  `nama_template_nonaktif_boleh_dipakai_ulang`; sweep live membuktikan
  buat-ulang nama yang sama → 201.
- **F-TPL-2 (Minor, UI, DIPERBAIKI):** tidak ada halaman kelola Template
  (lihat matriks). Halaman `/template` baru dibuat: CRUD penuh per usaha,
  edit memuat nilai lama, hapus berkonfirmasi, menu "Template Pesan".
- **F-UI-1 (Minor, UI, DIPERBAIKI):** tombol hapus/nonaktifkan tanpa
  konfirmasi di Bank, Sumber Data, Usaha, koneksi Kirim, Provider AI
  (Nonaktifkan + Putuskan OAuth). Semua kini memakai komponen
  `Konfirmasi` yang sama dengan halaman Kunci API.
- **F-UI-2 (Minor, UI, BELUM diperbaiki — dicatat jujur):** halaman Bank
  belum menyediakan edit entri Bank/Sumber Data di UI (backend PATCH
  lengkap dan teruji; pola edit sudah ada di halaman Template baru
  sebagai acuan). Dampak kecil: pemilik menghapus + membuat ulang entri.
  Layak dikerjakan sebagai pekerjaan lanjutan kecil, bukan penahan rilis.
- **Catatan sweep:** kegagalan 419 pada DELETE di putaran sweep pertama
  adalah bug SKRIP sweep (header XSRF tidak dikirim pada request tanpa
  body), bukan aplikasi — panel mengirim XSRF untuk semua non-GET.
  Skrip diperbaiki; putaran final 42/42.

## 10. Deploy + verifikasi live akhir

- Binary musl dibangun ulang + panel build; deploy via `ultiwa-ctl.sh`
  stop → salin binary/`public/` → `./bin/ultiwa migrate` (0020, 0021,
  0022 jalan) → `start-ultiwa.sh`. `https://chat.ozolab.id/up` 200,
  `/template` 200, seluruh layanan naik.
- DANWA tidak disentuh: publik `https://unofficial.edorabmadhani.my.id`
  200 pada awal dan akhir audit.

## 11. MENUNGGU PEMILIK (tetap)

1. **API key Kirim asli** → webhook/kirim/sinkron live; daftarkan URL
   webhook `https://chat.ozolab.id/webhook/kirim` + secret di panel Kirim.
2. **Nomor WA BARU untuk ULTIWA** (bukan nomor DANWA/OSC) → pairing,
   sinkron grup, report grup live.
3. **Consent OAuth ChatGPT + X (Grok)** — Claude dan Antigravity SUDAH
   terhubung oleh pemilik (22:24–22:25 WIB) dan kini bisa dicek dari
   panel; dua preset lain menunggu klik pemilik. Konfigurasi
   `ULTIWA_OAUTH_ANTIGRAVITY_CLIENT_SECRET` di env deploy juga milik
   pemilik (preset tampil nonaktif tanpanya saat reconnect).
4. **Provider AI api_key asli** (9Router dll) bila ingin rute non-OAuth.
5. **Nomor pemilik di Pengaturan** terisi → draf report + notifikasi
   handoff terkirim.
6. **Uji runtime paket VPS (Docker compose)** di VPS asli.
7. F-UI-2 (edit entri Bank/Sumber Data di UI) bila pemilik menginginkan.

## 12. Kesimpulan

**PASS.** Tiga sumbu perintah pemilik terverifikasi dengan bukti yang
dihasilkan ulang: CRUD dua sisi (sweep live 42/42 + matriks §6), fungsi
per modul (suite fake 157/157 + MCP live 11/11 + ringkasan cocok DB),
dan sinkronisasi (enumerasi kontrak penuh + diff payload kosong).
Seluruh cacat asli diperbaiki dan teruji ulang: F-TAUTAN-1 (pintu
darurat), F-OAUTH-1, F-OAUTH-2, F-TPL-1, F-TPL-2, F-UI-1 — ditambah
perbaikan endpoint userinfo Antigravity dari bukti live. Satu minor
terbuka dicatat jujur: F-UI-2.

## 13. KOREKSI & ADDENDUM — 2026-12-04 malam (pasca-audit, temuan pemilik)

### 13.1 Koreksi klaim pembersihan sweep (§6) — KLAIM LAMA SALAH

§6 menyatakan data sweep "sudah dibersihkan (0 baris AUDIT3 aktif
tersisa di DB live, diverifikasi SQL)". **Itu tidak benar.** Saat
pemilik membuka Pengaturan AI pada 22:54 WIB, DB live masih memuat
**29 baris sisa sweep `AUDIT3-*`**: provider_ai 12, usaha 6,
sumber_data 6, template_pesan 3, token_mcp 2. Penyebabnya konsisten
dengan temuan §13.2: `DELETE` saat itu hanya menonaktifkan
(soft-delete), sehingga "penghapusan" sweep tidak benar-benar
menghapus baris dan verifikasi SQL-nya hanya menghitung baris AKTIF.
Ke-29 baris sudah dihapus manual oleh agen utama malam itu juga
(backup dulu: `~/workspace/ultiwa-deploy/data/cadangan/
ultiwa-sebelum-bersih-audit3-*.sqlite`); DB live kini hanya berisi
data asli pemilik (provider Claude/Antigravity edo/9router, 1 usaha,
1 token MCP). Rescan menyeluruh pasca-perbaikan §13.2 (semua kolom
teks di 32 tabel, case-insensitive) menemukan **12 baris sisa lain**
yang luput dari pembersihan pertama: bank_jawaban 7 (pemicu
'audit3 …', semuanya nonaktif — seluruh isi tabel memang baris
sweep) dan jejak_mcp 5 (jejak milik kedua token sweep itu sendiri).
Keduabelasnya dihapus dengan backup terpisah
(`ultiwa-sebelum-bersih-audit3b-*.sqlite`). **Hasil rescan akhir:
0 string 'AUDIT3'/'audit3' di semua tabel DB live** — total 41 baris
sweep yang ternyata tertinggal, bukan 0 seperti diklaim §6.

### 13.2 Perbaikan: "Nonaktifkan" ≠ "Hapus" (F-UI-3)

Temuan pemilik 22:54 WIB: di Pengaturan AI, tombol berlabel
"Nonaktifkan" memanggil `DELETE /api/provider-ai/{id}` — dan
sebaliknya tidak ada tombol "Hapus" sama sekali. Akar masalahnya
sistemik: handler `destroy` di provider_ai/bank/sumber_data/
template/usaha semuanya hanya menyetel `aktif=false` (soft-delete),
sementara skema DB sebenarnya dirancang untuk hapus beneran
(FK cascade/null_on_delete). Perbaikan:

- **Backend:** `destroy` kelima handler kini menghapus baris secara
  permanen (`delete()`); menonaktifkan/mengaktifkan adalah aksi
  terpisah lewat `PATCH {aktif}` (token OAuth utuh — teruji).
  `GET /api/usaha` dan `GET /api/template` menerima
  `?termasuk_nonaktif=1` agar halaman kelola bisa menampilkan baris
  nonaktif (pemilih di halaman lain tetap aktif-saja).
- **Panel:** Pengaturan AI, Usaha, Bank Jawaban, Sumber Data, dan
  Template kini punya dua aksi terpisah dan jujur: tombol
  **Nonaktifkan/Aktifkan** (PATCH, dialog menyebut token/data tetap
  tersimpan) dan tombol **Hapus** (DELETE, dialog "DIHAPUS PERMANEN"
  + peringatan token OAuth ikut hilang / data anak usaha ikut
  terhapus). Toast diselaraskan ("dihapus permanen" vs
  "dinonaktifkan").
- **Terverifikasi sudah konsisten (tidak diubah):** Koneksi Kirim —
  "Hapus" → DELETE memang hard-delete; Token MCP — "Cabut" → DELETE
  memang mencabut (dicabut_pada), sesuai labelnya; Nomor unofficial —
  "Putuskan / hapus" → memutuskan sesi gateway, teks konfirmasinya
  menyebut sesi dihapus; Grup & Latihan tidak punya aksi
  hapus/nonaktif (PATCH grup = ubah setelan rekam/jadwal).
- Konsekuensi untuk matriks §6: kolom D pada Usaha/Bank/Sumber/
  Template/Provider kini berarti **hapus permanen**, bukan lagi
  "Hapus = nonaktif" seperti tertulis di tabel.

### 13.3 Daftar model kurasi diperluas

Deteksi model Claude hanya mengembalikan 5 model (temuan pemilik
22:59 WIB). `ai::model_kurasi` kini memuat katalog penuh yang
dilayani per dokumentasi resmi vendor per 2026-12-04 — Claude 19,
ChatGPT/Codex 6, Antigravity 16, Grok 8 (cadangan; live tetap
didahulukan). Rincian + sumber + ID retired yang sengaja dibuang:
docs/OAUTH-PRESETS.md §"Daftar model kurasi".
