# MCP ULTIWA — OAuth 2.1 + Tool Lengkap (Read / Edit / Delete)

Server MCP ULTIWA melayani klien MCP (Claude, ChatGPT, MCP Inspector, dsb.) di:

```
https://chat.ozolab.id/mcp
```

Login utamanya **OAuth 2.1** (sesuai spesifikasi otorisasi MCP): klien menemukan
endpoint lewat discovery, mendaftar sendiri (Dynamic Client Registration), pemilik
menyetujui cakupan akses di halaman persetujuan ULTIWA, lalu klien menerima token
akses berumur pendek + refresh token yang berotasi. Token statis lama tetap bekerja
(lihat bagian bawah).

> Catatan cakupan: PRD §9.5 dulu mengecualikan nomor/pengaturan/mode dari MCP.
> Atas perintah langsung pemilik (2026-12-05) MCP kini mencakup **semua fitur**
> dengan Read/Edit/Delete penuh — dokumen ini adalah rujukan yang berlaku.

## Cara menghubungkan klien MCP (untuk pemilik)

1. Di klien MCP Anda, tambahkan server kustom dengan URL `https://chat.ozolab.id/mcp`.
2. Klien akan membuka halaman login ULTIWA — masuk dengan akun Google superadmin.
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

Aturan keamanan:

- Hanya `authorization_code` + **PKCE S256** — `plain` ditolak; kode sekali pakai,
  berlaku **10 menit**.
- `redirect_uri` harus **persis sama** dengan yang terdaftar; pendaftaran menolak
  `http://` selain loopback (`localhost`/`127.0.0.1`/`[::1]`).
- Token akses berlaku **1 jam**; refresh token **30 hari** dan **berotasi** setiap
  dipakai (yang lama langsung mati).
- Semua token tersimpan sebagai **hash SHA-256**; token utuh tidak pernah disimpan
  atau ditampilkan ulang.
- Hanya superadmin yang bisa menyetujui; persetujuan dicatat per klien.

## Cakupan (scope)

| Scope | Hak |
| --- | --- |
| `mcp:baca` | Tool baca saja |
| `mcp:tulis` | Baca + tambah/ubah/kirim/setujui |
| `mcp:hapus` | Semua, termasuk hapus permanen & cabut token/klien |

Cakupan bersifat inklusif: `mcp:hapus` ⊃ `mcp:tulis` ⊃ `mcp:baca`. Token dengan
cakupan kurang yang memanggil tool di atas tingkatnya menerima error JSON-RPC
`-32001` yang menyebut scope yang dibutuhkan, dan percobaannya tercatat di jejak.

## Aturan tool

- **92 tool** (daftar lengkap di bawah).
- Setiap tool ubah/tambah/hapus **wajib** menyertakan parameter `alasan` (string
  bebas) — tanpa alasan, panggilan ditolak (`-32602`). Alasan tersimpan di jejak.
- **Semua** panggilan (berhasil/gagal/ditolak) tercatat di `jejak_mcp`: tool,
  argumen (kunci bernama `api_key`/`secret`/`password`/`sandi`/`token` disamarkan
  `****`), hasil, alasan, dan identitas pemanggil (token statis atau klien OAuth).
- Hapus bersifat **permanen** (DELETE sungguhan), sama seperti panel.
- Scoping usaha ditegakkan di setiap tool: resource usaha lain tidak bisa
  dibaca/diubah/dihapus lewat usaha yang salah.
- Tool daftar memakai `batas` (default 50, maks. 200) + `offset`.
- Rahasia (API key provider, token sumber data, nomor WA) selalu tersamar
  `****` + 4 karakter terakhir di keluaran tool.

## Katalog tool (92)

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
`log_error_daftar`, `log_error_ambil`.

### Tulis (mcp:tulis)
`tambah_usaha`, `ubah_usaha`, `tambah_nomor`, `ubah_nomor`, `jeda_percakapan`,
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
`impor_koreksi_massal`.

Catatan: `deteksi_model_provider` memanggil API provider dan **menyimpan** daftar
model hasil deteksi ke provider (perilaku sama dengan tombol Cek/Deteksi di panel),
jadi ia termasuk tingkat tulis.

### Hapus (mcp:hapus)
`hapus_usaha`, `hapus_nomor` *(menolak nomor resmi/Kirim — nonaktifkan dari panel)*,
`hapus_provider`, `hapus_bank`, `hapus_sumber` *(menolak sumber internal "Fakta dari
Dokumen")*, `hapus_fakta`, `hapus_dokumen`, `hapus_sinonim` *(kamus dasar global
terkunci)*, `hapus_template`, `cabut_token_mcp`, `cabut_klien_oauth`.

## Token statis (lama)

Token dari tabel `token_mcp` (dibuat di panel **Kunci API → Token Statis (lama)**)
tetap diterima sebagai Bearer:

- cakupan `baca` → hanya tool baca (setara `mcp:baca`);
- cakupan `baca+ubah` → semua tingkat termasuk hapus (perilaku historis).

Untuk klien baru, gunakan OAuth. Token statis tidak punya kedaluwarsa dan tidak
bisa dibatasi per-tingkat sehalus scope OAuth.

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

Empat tool impor memetakan data sistem lama (OSC) ke skema latihan ULTIWA:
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
