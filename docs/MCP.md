# MCP WaBotLearning — OAuth 2.1 + Tool Lengkap (Read / Edit / Delete)

Server MCP WaBotLearning melayani klien MCP (Claude, ChatGPT, MCP Inspector, dsb.) di:

```
https://wabot.example.com/mcp
```

Login utamanya **OAuth 2.1** (sesuai spesifikasi otorisasi MCP): klien menemukan
endpoint lewat discovery, mendaftar sendiri (Dynamic Client Registration), pemilik
menyetujui cakupan akses di halaman persetujuan WaBotLearning, lalu klien menerima token
akses berumur pendek + refresh token yang berotasi. Token statis lama tetap bekerja
(lihat bagian bawah).

> Catatan cakupan: PRD §9.5 dulu mengecualikan nomor/pengaturan/mode dari MCP.
> Atas perintah langsung pemilik (2026-12-05) MCP kini mencakup **semua fitur**
> dengan Read/Edit/Delete penuh — dokumen ini adalah rujukan yang berlaku.

## Cara menghubungkan klien MCP (untuk pemilik)

1. Di klien MCP Anda, tambahkan server kustom dengan URL `https://wabot.example.com/mcp`.
2. Klien akan membuka halaman login WaBotLearning — masuk dengan akun Google superadmin.
3. Muncul halaman **persetujuan**: nama aplikasi, client ID, alamat kembali, dan
   cakupan yang diminta. Klik **Hubungkan** (atau **Batal** untuk menolak).
4. Klien langsung bisa memakai tool sesuai cakupannya. Selesai — tidak ada token
   yang perlu disalin manual.

Mengelola koneksi: panel **Kunci API** (`/kunci-api`) menampilkan klien OAuth yang
terhubung (cakupan, terakhir dipakai, token aktif) dengan tombol **Cabut Klien** /
**Cabut** per token. Pencabutan berlaku seketika.

## Endpoint OAuth

| Endpoint | Fungsi |
| --- | --- |
| `GET /.well-known/oauth-protected-resource` | Metadata sumber terlindungi (RFC 9728) — menunjuk server ini sebagai authorization server-nya |
| `GET /.well-known/oauth-authorization-server` | Metadata authorization server (RFC 8414) |
| `POST /oauth/register` | Dynamic Client Registration (RFC 7591) — klien publik, tanpa secret |
| `GET /oauth/authorize` | Memulai authorization code flow; wajib sesi superadmin; menampilkan halaman persetujuan `/persetujuan-mcp` |
| `POST /oauth/token` | Tukar kode → token; juga grant `refresh_token` |

Registrasi klien (`POST /oauth/register`) selalu menjawab **JSON**:

- sukses → **201** + metadata klien (termasuk `client_id`);
- metadata tidak sah → **400** `{"error": "invalid_client_metadata", ...}`
  (atau `invalid_redirect_uri` khusus untuk masalah `redirect_uris`);
- dibatasi **10 percobaan per jam per IP** — selebihnya **429**
  `{"error": "rate_limited", ...}` + header `Retry-After`.

Endpoint `/mcp` bersifat **POST-only**: metode lain dijawab **405** dengan
header `Allow: POST`. Panggilan tanpa/dengan token tidak sah dijawab **401**
dengan header `WWW-Authenticate: Bearer resource_metadata="https://wabot.example.com/.well-known/oauth-protected-resource", scope="…"`.

Aturan keamanan:

- Hanya `authorization_code` + **PKCE S256** — `plain` ditolak; kode sekali pakai,
  berlaku **10 menit**.
- `redirect_uri` harus **persis sama** dengan yang terdaftar; pendaftaran menolak
  `http://` selain loopback (`localhost`/`127.0.0.1`/`[::1]`).
- Token akses berlaku **1 jam**; refresh token **30 hari** dan **berotasi** setiap
  dipakai (yang lama langsung mati).
- **Deteksi pemakaian ulang refresh token aktif**: refresh token yang sudah
  dirotasi lalu dipakai lagi dianggap bocor — **seluruh rumpun token** klien
  (semua pasangan sejak satu authorization code) langsung dicabut, kejadian
  dicatat sebagai peringatan di Log Error, dan klien harus menghubungkan ulang.
- Semua token tersimpan sebagai **hash SHA-256**; token utuh tidak pernah disimpan
  atau ditampilkan ulang.
- Hanya superadmin yang bisa menyetujui; persetujuan dicatat per klien.

## Cakupan (scope)

| Scope | Hak |
| --- | --- |
| `mcp:baca` | Tool baca saja |
| `mcp:tulis` | Baca + tambah/ubah/kirim/setujui |
| `mcp:hapus` | Semua hak data, termasuk hapus permanen |
| `mcp:admin` | Control-plane: mencabut kredensial lewat MCP (`cabut_token_mcp`, `cabut_klien_oauth`) — di atas `mcp:hapus` |

Cakupan data bersifat inklusif: `mcp:hapus` ⊃ `mcp:tulis` ⊃ `mcp:baca`.
`mcp:admin` **berdiri sendiri**: tidak tersirat dari `mcp:hapus` dan tidak
menyiratkan hak data apa pun. Token dengan cakupan kurang yang memanggil tool
di atas tingkatnya menerima error JSON-RPC `-32001` yang menyebut scope yang
dibutuhkan, dan percobaannya tercatat di jejak.

### Penjagaan tool pencabutan kredensial

`cabut_token_mcp` dan `cabut_klien_oauth` adalah control-plane di data-plane,
jadi keduanya dijaga berlapis (audit A2A 2026-12-05):

1. **Wajib `mcp:hapus` + `mcp:admin`.** Token statis tidak pernah punya
   `mcp:admin`, jadi pencabutan lewat token statis selalu ditolak di MCP —
   panel Kunci API adalah jalurnya.
2. **Kredensial terlindungi tidak bisa dicabut lewat MCP sama sekali.**
   Token statis dan klien OAuth punya penanda `terlindungi` (diatur dari
   panel Kunci API, tombol **Lindungi**); pencabutannya hanya dari panel.
3. **Non-eskalasi:** pemanggil tidak bisa mencabut kredensial yang tingkat
   hak datanya (baca=1, tulis=2, hapus/`baca+ubah`=3) melebihi tingkat
   pemanggil sendiri. `mcp:admin` bukan hak data sehingga tidak menaikkan
   tingkat ini.
4. Setiap pencabutan yang **berhasil** — dan setiap penolakan di atas —
   tercatat di `jejak_mcp` **dan** sebagai peringatan di halaman **Log Error**.

## Aturan tool

- **99 tool** (daftar lengkap di bawah).
- Setiap tool ubah/tambah/hapus **wajib** menyertakan parameter `alasan` (string
  bebas) — tanpa alasan, panggilan ditolak (`-32602`). Alasan tersimpan di jejak.
  Alasan juga divalidasi **anti-placeholder**: ditolak (`-32602`) bila kurang
  dari 3 karakter, persis kata uji (`test`/`coba`/`asdf`), atau satu karakter
  yang diulang (`aaa`, `---`, `...`). Alasan pendek yang nyata (mis. `fix`,
  `uji`) tetap diterima.
- **Semua** panggilan (berhasil/gagal/ditolak) tercatat di `jejak_mcp`: tool,
  argumen (nilai pada kunci rahasia — `token`, `api_key`, `secret`,
  `authorization`, `password`, `sandi`, `kredensial`, `otp`, dll — disamarkan
  `****` + 4 karakter terakhir secara **rekursif**, termasuk di dalam objek dan
  array bersarang; helper masking yang sama dengan Log Error), hasil, alasan,
  dan identitas pemanggil (token statis atau klien OAuth).
- Hapus bersifat **permanen** (DELETE sungguhan), sama seperti panel.
- Scoping usaha ditegakkan di setiap tool: resource usaha lain tidak bisa
  dibaca/diubah/dihapus lewat usaha yang salah.
- Nomor punya sakelar `aktif` yang terpisah dari `status` koneksi: nomor baru
  mulai **nonaktif** — chat masuk tetap dicatat tapi pipeline auto-reply tidak
  berjalan (tanpa balasan bank/AI, tanpa notifikasi handoff) sampai pemilik
  mengaktifkannya. `aktif` terbaca di `daftar_nomor`/`baca_nomor`/`ringkasan`
  dan bisa diubah lewat `ubah_nomor` (parameter `aktif`).
- Nomor bisa ditempel ke **banyak usaha** sekaligus (multi-usaha, pivot
  `nomor_usaha`). `daftar_nomor`/`baca_nomor`/`ubah_nomor` mengekspos
  `usaha`: daftar `{id, utama}` terurut utama-dulu, plus `usaha_utama_id`;
  `usaha_id` tetap berarti usaha utama (cermin). `ubah_nomor` menerima
  `usaha_ids` (array, menggantikan himpunan lama; kosong = lepas semua)
  + `usaha_utama_id` (wajib anggota `usaha_ids`); parameter lama
  `usaha_id` tetap diterima sebagai himpunan satu anggota sekaligus
  utama. Routing auto-reply nomor multi-usaha = GABUNG PENGETAHUAN:
  bank/dokumen/sinonim dicari lintas semua usaha yang ditempel,
  placeholder dirender dari sumber data usaha pemilik entri bank yang
  cocok; persona dan pencatatan tak-terjawab mengikuti usaha utama.
- Tool daftar memakai `batas` (default 50, maks. 200) + `offset`.
- Rahasia (API key provider, token sumber data, nomor WA) selalu tersamar
  `****` + 4 karakter terakhir di keluaran tool.

## Katalog tool (99)

### Baca (mcp:baca)
`ringkasan`, `daftar_usaha`, `baca_usaha`, `daftar_nomor`, `baca_nomor`,
`daftar_percakapan`, `baca_percakapan`, `cari_pesan`, `daftar_grup`,
`daftar_report`, `baca_report`, `daftar_provider`, `baca_provider`,
`deteksi_model_provider` *(tulis: menyimpan hasil deteksi — lihat catatan)*,
`daftar_fungsi_ai`, `daftar_bank`, `daftar_sumber`, `baca_sumber`, `daftar_fakta`,
`daftar_usulan_sumber`, `daftar_dokumen`, `baca_dokumen`, `daftar_sinonim`,
`cari_sinonim` *(dengan `pakai_ai: true` ikut meminta kandidat AI — tingkat tulis)*,
`daftar_usulan_sinonim`, `daftar_kata_kamus`, `daftar_tak_terjawab`,
`daftar_template`, `baca_template`, `daftar_sesi_latihan`, `baca_sesi_latihan`,
`daftar_usulan_bank`, `baca_pengaturan`, `daftar_token_mcp`, `daftar_klien_oauth`,
`log_error_daftar`, `log_error_ambil`, `jadwal_latihan_daftar`, `ambil_persona`.

### Tulis (mcp:tulis)
`tambah_usaha`, `ubah_usaha`, `tambah_nomor`, `ubah_nomor`, `putus_nomor` *(putuskan sesi gateway — kredensial dipertahankan, baris ditandai terputus)*, `jeda_percakapan`,
`lanjutkan_percakapan`, `ambil_alih`, `kirim_balasan`, `kirim_balasan_template`,
`tambah_provider`, `ubah_provider`, `ubah_fungsi_ai`, `tambah_bank`, `ubah_bank`,
`tambah_sumber`, `ubah_sumber`, `ubah_fakta`, `setujui_usulan_sumber`,
`tolak_usulan_sumber`, `ubah_dokumen`, `proses_ulang_dokumen`,
`ekstrak_sumber_dokumen`, `tambah_sinonim`, `ubah_sinonim`,
`setujui_usulan_sinonim`, `tolak_usulan_sinonim`, `aksi_tak_terjawab`,
`tambah_template`, `ubah_template`, `ubah_grup`, `buat_report_grup`,
`setujui_report`, `tolak_report`, `mulai_latihan`, `setujui_usulan_bank`,
`tolak_usulan_bank`, `ubah_pengaturan`, `tambah_bank_massal`,
`tambah_sinonim_massal`, `tambah_fakta_massal`, `impor_skenario_massal`,
`impor_riwayat_latihan_massal`, `impor_nilai_ujian_massal`,
`impor_koreksi_massal`, `jadwal_latihan_tambah`, `jadwal_latihan_ubah`,
`ubah_persona`.

Catatan: `deteksi_model_provider` memanggil API provider dan **menyimpan** daftar
model hasil deteksi ke provider (perilaku sama dengan tombol Cek/Deteksi di panel),
jadi ia termasuk tingkat tulis.

### Hapus (mcp:hapus)
`hapus_usaha`, `hapus_nomor` *(menolak nomor resmi/Kirim — nonaktifkan dari panel)*,
`hapus_provider`, `hapus_bank`, `hapus_sumber` *(menolak sumber internal "Fakta dari
Dokumen")*, `hapus_fakta`, `hapus_dokumen`, `hapus_sinonim` *(kamus dasar global
terkunci)*, `hapus_template`, `jadwal_latihan_hapus`, `cabut_token_mcp` *(+ `mcp:admin`)*,
`cabut_klien_oauth` *(+ `mcp:admin`)*.

## Token statis (lama)

Token dari tabel `token_mcp` (dibuat di panel **Kunci API → Token Statis (lama)**)
tetap diterima sebagai Bearer:

- cakupan `baca` → hanya tool baca (setara `mcp:baca`);
- cakupan `baca+ubah` → semua tingkat hak data termasuk hapus (perilaku
  historis) — tetapi **tidak** termasuk `mcp:admin`, jadi token statis tidak
  bisa mencabut kredensial lewat MCP.

Kedaluwarsa (tahap 1, audit A2A 2026-12-05):

- Token statis **baru** selalu punya masa berlaku: bawaan **90 hari**, bisa
  diatur 1–90 hari saat pembuatan (`masa_berlaku_hari` di API / kolom Masa
  berlaku di panel); di atas 90 hari ditolak. Token yang lewat masa berlakunya
  ditolak dengan pesan jelas "Token MCP sudah kedaluwarsa".
- Token **warisan** yang dibuat sebelum fitur ini (`kedaluwarsa_pada` kosong)
  **tetap berlaku** pada tahap ini — panel menandainya dengan lencana merah
  **"tanpa kedaluwarsa — risiko audit"**; token yang akan kedaluwarsa dalam
  14 hari ditandai lencana kuning. Penonaktifan paksa token warisan adalah
  tahap berikutnya atas keputusan pemilik, bukan otomatis.
- Token statis bisa ditandai **terlindungi** dari panel (tidak bisa dicabut
  lewat MCP).

Untuk klien baru, gunakan OAuth — scope-nya lebih halus dan tokennya berumur
pendek.

## Tool massal & impor migrasi

Untuk migrasi data dalam jumlah besar (perintah pemilik 2026-12-05), tool
satu-entri tidak cukup — tersedia tool batch. Semua `mcp:tulis`, wajib
`alasan`, dan mengembalikan hasil **per item**: satu item rusak tidak
menggagalkan batch. Setiap panggilan juga menulis satu baris jejak rincian
berisi peta id hasil (untuk impor: `id_sumber` → `id_baru`) sebagai log
migrasi.

### Tambah massal (maks 100 item/panggilan)

- `tambah_bank_massal` `{usaha_id, entri: [{pemicu, jawaban, kata_unit?, aktif?}], alasan}`
  → `{total, sukses, gagal, hasil: [{indeks, sukses, id_baru?|galat?}]}`
- `tambah_sinonim_massal` `{usaha_id, grup: [{label, kata: [≥2], varian_typo?}], alasan}` — bentuk hasil sama.
- `tambah_fakta_massal` `{usaha_id, entri: [{kunci, nilai, label?}], alasan}` — kunci yang sudah dipakai fakta lain gagal per item (tidak ditimpa).

### Impor latihan dari sistem lama (maks 200 item/panggilan)

Empat tool impor memetakan data sistem lama (OSC) ke skema latihan WaBotLearning:
skenario → `sesi_latihan`, riwayat → `pesan_latihan`, nilai ujian → skor
pada sesi, koreksi → `usulan_bank` (status dipertahankan; koreksi berstatus
`disetujui` TIDAK otomatis membuat entri bank — setujui lewat tool/panel
bila ingin diterapkan). Semua item membawa `id_sumber` (id di sistem lama)
dan bersifat **idempoten**: argumen `mode` = `lewati` (bawaan; duplikat
dilewati) atau `timpa` (duplikat diperbarui). Hasil per item:
`{indeks, id_sumber, aksi: dibuat|dilewati|ditumpa|gagal, id_baru, galat?}`
plus hitungan `{dibuat, dilewati, ditimpa, gagal}` — menjalankan batch yang
sama dua kali aman dan tidak menggandakan data.

- `impor_skenario_massal` — item: `{id_sumber, mode: latihan|ujian, topik?, jumlah_giliran?, status?, dibuat_pada?, selesai_pada?}` (waktu = detik epoch).
- `impor_riwayat_latihan_massal` — item: `{id_sumber, sesi_id_sumber, peran: siswa|cs|juri, isi, skor_giliran?, waktu?}`. `sesi_id_sumber` diterjemahkan server ke sesi hasil impor; yang tidak ketemu gagal per item dengan alasan jelas.
- `impor_nilai_ujian_massal` — item: `{sesi_id_sumber, skor, lulus?, ringkasan_juri?, selesai_pada?}`. `lulus` dihitung dari ambang lulus bila tidak disertakan. Sesi tanpa skor dihitung `dibuat`; yang sudah punya skor dilewati (atau `ditumpa` dengan mode timpa).
- `impor_koreksi_massal` — item: `{id_sumber, sesi_id_sumber, pemicu, jawaban, kata_unit?, status: menunggu|disetujui|ditolak, dibuat_pada?}`.

Urutan migrasi: skenario → riwayat/nilai/koreksi. Untuk riwayat ±266.925
baris: pecah menjadi panggilan-panggilan 200 item (±1.335 panggilan),
urut per sesi tidak wajib — rujukan diterjemahkan per item. Ulangi
panggilan yang terputus apa adanya; duplikat otomatis dilewati.

## Jadwal Latihan 24 Jam

Sesi latihan/ujian bisa berjalan otomatis terjadwal (perintah pemilik
2026-12-05) — scheduler memeriksa tiap menit dan membuat sesi lewat jalur
yang sama dengan tombol Mulai Sesi di panel. Pola jadwal:

- `interval` — tiap `interval_jam` jam (1–24) dari titik jalan terakhir;
- `harian` — tiap hari pada `jam_harian` (`HH:MM`, **WIB**).

Bila sesi sebelumnya dari jadwal yang sama masih berjalan, putaran itu
dilewati (tercatat sebagai peringatan di Log Error) dan titik berikutnya
digeser ke slot selanjutnya — sesi tidak menumpuk. Kegagalan sesi tercatat
di Log Error (sumber `latihan`/`ai`); 3 kegagalan beruntun menambah satu
peringatan khusus. Jadwal tidak menonaktifkan dirinya sendiri.

Tool: `jadwal_latihan_daftar` (baca), `jadwal_latihan_tambah` +
`jadwal_latihan_ubah` (tulis, alasan wajib), `jadwal_latihan_hapus`
(hapus, alasan wajib). Sesi hasil jadwal membawa `jadwal_id` dan tampil
dengan lencana "jadwal" di panel.
