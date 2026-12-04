# ULTIWA — Product Requirements Document

Tanggal: 4 Des 2026. Status: disetujui pemilik untuk masuk rencana kerja (4 Des 2026), termasuk
UI ozorapanel dan MCP server.

## 1. Maksud

ULTIWA adalah satu panel WhatsApp untuk usaha-usaha milik pemilik sendiri. Panel ini menggantikan
dua produk yang sekarang dirawat terpisah:

- **OSC (Ozora Support Center):** CS 1-on-1 lewat WhatsApp resmi (Kirim / Cloud API). Isinya
  auto-reply, bank jawaban, serta latihan dan ujian bot.
- **DANWA:** WhatsApp tidak resmi (Baileys). Fungsinya merekam grup komunitas dan membuat report
  harian grup.

**Kenapa:** pemilik tidak mau lagi menyalin dan merawat produk yang mirip. Fitur cukup dibuat sekali,
lalu bisa jalan di nomor resmi, nomor tidak resmi, atau campuran keduanya.

**Seperti apa kalau berhasil:** satu login dan satu panel. Setiap nomor WA, resmi atau tidak, punya
fitur yang sama sejauh jalurnya mengizinkan. Aplikasi yang sama bisa dipasang di VPS maupun di VM MUSE.

## 2. Pengguna

- Hanya pemilik. Tidak ada staf, tidak ada peran, dan tidak ada billing.
- Login lewat Google OAuth. Hanya satu email superadmin yang diizinkan.

## 3. Konsep inti

### 3.1 Jalur
Jalur adalah cara ULTIWA tersambung ke WhatsApp.

| Jalur | Teknologi | Bisa | Tidak bisa |
|---|---|---|---|
| **Official** | Kirim API (`kirim.ozolab.id`), di belakangnya WhatsApp Cloud API | Chat 1-on-1, template di luar jendela 24 jam | Membaca atau mengirim ke grup |
| **Unofficial** | Gateway Baileys (Node) milik ULTIWA | Chat 1-on-1, grup | Jaminan resmi (ada risiko ban nomor) |

Fitur ditulis sekali di atas antarmuka jalur yang sama, yaitu "terima pesan", "kirim pesan", dan
"status nomor". Fitur yang butuh grup hanya muncul pada nomor unofficial.

### 3.2 Mode jalur (pengaturan)
Pengaturan global punya tiga pilihan:
- **Cloud API saja:** gateway Baileys tidak dinyalakan, dan menu grup disembunyikan.
- **Baileys saja:** pengaturan Kirim disembunyikan.
- **Campuran:** keduanya aktif. Setiap nomor punya jalurnya sendiri.

### 3.3 Usaha dan mode usaha
- Usaha adalah pengelompokan ringan, misalnya cuci mobil atau komunitas AI. Setiap nomor dan setiap
  grup menempel ke satu usaha.
- Bank jawaban, aturan auto-reply, sumber data live, dan gaya bahasa AI berlaku per usaha.
- **Mode usaha** (pengaturan): *satu usaha* (pemilih usaha disembunyikan, semua masuk ke usaha
  bawaan) atau *multi usaha*.
- Ini bukan multi-tenant. Datanya tetap satu dan login-nya tetap satu.

### 3.4 Target pasang
Aplikasi yang sama punya dua cara pasang:
- **VPS** (contoh: cryptoedge-vps): Docker, dengan nginx host di depannya.
- **VM MUSE**: tanpa Docker dan tanpa UDP. Proses dijaga skrip supervisor, dan akses publik lewat
  Cloudflare tunnel. Polanya sudah terbukti di DANWA.

## 4. Tujuan (v1)

1. **Login Google.** Semua halaman wajib login, kecuali halaman login, callback OAuth, webhook Kirim,
   dan cek hidup. Ada pintu darurat lewat perintah CLI yang mencetak tautan masuk sekali pakai.
2. **Pengaturan:** mode jalur, mode usaha, provider AI, koneksi Kirim, dan nomor WA pemilik
   (tujuan draf report dan notifikasi handoff).
3. **Koneksi Kirim cukup dengan API key.** Pemilik menempel API key dari kirim.ozolab.id di panel.
   ULTIWA mengecek key itu ke Kirim, menyimpannya terenkripsi, dan menampilkannya tersamar
   (`****a1b2`). Satu API key Kirim mewakili satu nomor resmi: `GET /v1/me` mengembalikan
   `phone.display_phone_number`. Nomor itu lalu ditempelkan ke usaha. Kalau ada beberapa nomor resmi,
   setiap nomor memakai key-nya sendiri. Webhook pesan masuk diarahkan ke ULTIWA dengan secret.
4. **Nomor unofficial:** tambah nomor lewat QR atau pairing code. Status per nomor: `connected`,
   `reconnecting`, `slow-retry`, `qr`, `needs-manual`. Nomor tersambung lagi sendiri setelah restart.
5. **Percakapan:** kotak masuk 1-on-1 gabungan dari semua nomor dan jalur. Balas dari panel lewat
   langkah konfirmasi. Untuk nomor official, aturan jendela 24 jam berlaku, dan di luar jendela hanya
   template yang bisa dikirim.
6. **Auto-reply** per nomor (on/off), dengan jeda per chat. Aturannya mengikuti OSC:
   - kata minta-manusia atau kata sensitif (termasuk diskon dan nego) → handoff tetap;
   - pemicu bank cocok ≥80% dan unitnya disebut → jawaban bank dikirim apa adanya;
   - selain itu → AI.
7. **Bank jawaban** per usaha. Placeholder (`{{harga_cuci}}`, `{{produk:x}}`, `{{layanan:x}}`) diisi
   live dari sumber data MCP milik usaha itu, misalnya Mawis.
8. **Latihan dan ujian:** bot siswa dan bot juri, masing-masing dengan provider dan model sendiri.
   Koreksi dari latihan memperbarui bank.
9. **Grup** (unofficial saja):
   - pilih grup yang direkam;
   - pesan grup tersimpan;
   - report harian terjadwal per grup (jam terbit, periode 24 jam, template, gaya bahasa);
   - report dikirim sebagai **draf** ke WA pemilik, lalu baru diposting ke grup setelah pemilik
     menyetujuinya di panel.
10. **Ringkasan:** hitungan hari ini (pesan masuk, dijawab bank, dijawab AI, handoff), status semua
    nomor, dan report grup yang menunggu persetujuan.
11. **Dua target pasang jalan:** VPS dan VM MUSE, dari build yang sama.
12. **MCP server** untuk Claude, dengan token dari panel. Rinciannya ada di §9.5.

## 5. Bukan tujuan (v1)

- Memindahkan data lama dari OSC dan DANWA. Dikerjakan nanti, atas arahan pemilik.
- Mematikan OSC dan DANWA. Dikerjakan nanti, atas arahan pemilik.
- Banyak pengguna, peran, staf, billing, atau multi-tenant.
- Kirim massal (blast), broadcast, dan jadwal pesan ke kontak.
- Fitur Asisten Hub lama: Panen, snapshot hub.db, `/kantor/acara`, dan dokumen RAG hub.
- Pesan dari kanal non-WhatsApp (Messenger, Instagram, Threads) yang di OSC hanya tampil sebagai label.

## 6. Larangan (anti-goal)

V1 gagal walaupun "jalan" kalau salah satu hal berikut terjadi:
- Panel bisa dibuka tanpa login, walau sebentar.
- Satu pelanggan dibalas dua mesin. Selama OSC atau DANWA masih hidup, nomor yang sama tidak boleh
  auto-reply di ULTIWA. ULTIWA menolak menyalakan auto-reply pada nomor yang ditandai "masih dipakai
  sistem lama".
- Report diposting ke grup tanpa persetujuan pemilik.
- Rahasia (API key Kirim, key AI, token MCP, sesi WA) masuk ke repo, log, atau chat. Di layar, rahasia
  hanya tampil tersamar.
- Nomor unofficial dipakai dengan pola yang memancing ban, misalnya reconnect paksa berulang pada
  penolakan 405, atau kirim beruntun tanpa jeda.
- Memasang ULTIWA mengganggu aplikasi lain di server yang sama.

## 7. Batasan

- **Inti panel:** Laravel Rust (`laravel/rust-framework`, v0.2.0 beta, butuh Rust ≥1.99, di atas
  Axum dan Tokio). Hasil build-nya satu binary, dengan migrasi ikut di dalamnya. Fitur yang menurut
  dokumentasinya sudah ada: social login Google, session auth, queue (driver database), scheduler,
  enkripsi kolom, HTTP client, websockets, SQLite/MySQL/Postgres, dan Inertia (React). Karena masih
  sebelum 1.0, API bisa berubah.
- **Gateway unofficial:** Node + Baileys, karena library WA tidak resmi yang matang hanya ada di Node.
  Pengalaman DANWA dibawa ke sini: status per device, slow-retry tiap 15 menit, fallback versi WA Web
  saat kena 405, dan berhenti menunggu manusia pada 401/403/405/411/440/515 yang berulang.
- **Database:** SQLite, satu file, cocok untuk kedua target pasang.
- **VM MUSE:** tidak ada Docker, UDP diblokir, egress lewat CONNECT proxy, dan butuh Cloudflare tunnel
  untuk akses publik dan webhook Kirim.
- **Aturan global pemilik:** tidak ada `sudo` di mana pun.
- **Kirim:** pakai `Idempotency-Key` di setiap kirim, timeout 20 detik, dan tanpa retry otomatis
  untuk POST.

## 8. Pendekatan yang dipertimbangkan

1. **Laravel Rust + gateway Node (dipilih pemilik).** Inti panel jadi satu binary, sehingga
   memasangnya di VM MUSE cukup dengan menyalin binary dan foldernya. Hemat RAM. Kekurangannya:
   framework masih beta, dan fitur OSC harus ditulis ulang. Kode dan test OSC dipakai sebagai acuan
   perilaku.
2. **Laravel PHP 12 + gateway Node.** Paling matang dan bisa memakai ulang kode OSC. Tapi di VM MUSE
   harus memakai chroot PHP seperti DANWA, yang terbukti rapuh. Kalau nanti pindah ke Rust, kerjanya
   dua kali.
3. **Rust untuk semuanya, termasuk WA.** Tidak dipilih, karena port Baileys di Rust belum terbukti
   matang dan risiko ban paling besar ada di lapisan ini.

**Pagar pengaman:** langkah pertama pembangunan adalah spike Laravel Rust. Spike ini memastikan:
- build binary Linux x86_64 berhasil;
- login Google jalan;
- queue database di SQLite jalan;
- scheduler jalan;
- kolom terenkripsi jalan;
- build `dist/` ozorapanel disajikan binary, dan halaman login → Google → `/api/auth/saya` jalan
  dengan driver `rest` di origin yang sama;
- endpoint `/mcp` dengan satu tool contoh bisa dipanggil dari Claude Code;
- binary jalan di VM MUSE.

Kalau ada syarat yang gagal dan tidak bisa diakali, pembangunan kembali ke pemilik untuk memilih
pendekatan 2.

## 9. Rancangan garis besar

### 9.1 Komponen
```
ULTIWA
├── ultiwa (binary Laravel Rust)
│   ├── web         : JSON API /api/*, login Google, webhook Kirim,
│   │                 dan file statis panel (dist/ ozorapanel)
│   ├── queue:work  : proses pesan masuk, auto-reply, AI, kirim
│   └── schedule    : report grup, latihan terjadwal, cek status nomor
├── gateway (Node + Baileys)   : hanya bila mode jalur ≠ "Cloud API saja"
│   └── HTTP internal 127.0.0.1, dengan token bersama
└── data/
    ├── ultiwa.sqlite
    ├── storage/
    └── wa-credentials/        : sesi Baileys per nomor
```

### 9.2 Kontrak jalur
- **Masuk:** Kirim (webhook) dan gateway (POST internal ke binary) sama-sama diubah menjadi satu
  bentuk `PesanMasuk`: nomor, pengirim, grup atau bukan, teks, media, dan waktu. Setelah itu fitur
  hanya melihat `PesanMasuk`.
- **Keluar:** `KirimPesan(nomor, tujuan, isi)`. Pengirim dipilih menurut jalur nomor. Untuk jalur
  official, jendela 24 jam dicek dulu.
- **Status:** setiap nomor melaporkan status ke binary. Binary menyimpan status itu dan
  menampilkannya di panel.

### 9.3 Paket pasang
- **VPS:** `docker compose` dengan layanan `web`, `worker`, `scheduler`, dan `gateway`, plus volume
  `data/`. Port hanya di 127.0.0.1, dan nginx host yang menangani domain dan TLS.
- **VM MUSE:** skrip `ultiwa-ctl.sh start|stop|status` menjalankan proses yang sama di bawah loop
  penjaga (flock + pidfile, bukan `pkill -f`), ditambah tunnel. Scheduler jalan sebagai proses
  `schedule:work` (atau loop yang memanggil `schedule:run` tiap menit), karena belum pasti ada cron
  di sana.
- **Konfigurasi:** `.env` berisi pengaturan pasang, seperti `APP_URL`, path data, dan email
  superadmin. Pengaturan produk (mode jalur, mode usaha, key Kirim, provider AI) diatur dari panel
  dan disimpan di DB.

### 9.4 Tampilan panel: ozorapanel (keputusan pemilik)
- UI memakai template **ozorapanel** (`github.com/edorabma9304/ozorapanel`): Vite + React 19 +
  TypeScript + Tailwind 4 + TanStack Router. Bahasa Indonesia, mode terang/gelap, palet perintah,
  login Google, lolos WCAG 2.1 AA.
- **Cara sambung (keputusan penyusun):** ozorapanel tetap jadi SPA. Hasil `pnpm build` (`dist/`)
  disajikan oleh binary ULTIWA dari origin yang sama, dan data diambil lewat driver `rest`
  (`VITE_DATA_DRIVER=rest`). Laravel Rust tidak memakai Inertia. Laravel Rust hanya menyediakan
  JSON API sesuai kontrak ozorapanel (`docs/RESEP.md` §5):
  - balasan `{ success, data, message }`;
  - `GET/POST/PATCH/DELETE /api/<koleksi>` dengan `halaman`, `per_halaman`, `cari`, `urut`;
  - `GET /api/auth/saya` (401 bila belum masuk) dan `GET /api/auth/google`.
  - Karena origin-nya sama, sesi tetap memakai cookie `HttpOnly` dan tidak perlu CORS atau token di
    browser.
  - Alasannya: template bisa dipakai apa adanya dan tetap mudah diperbarui dari repo induknya.
    Router TanStack juga tidak bentrok dengan routing Inertia.
- Template dirapikan dengan `pnpm demo:strip`. Yang dipakai: kerangka, login, Pengaturan, Jejak
  audit, pustaka komponen, serta pola halaman Obrolan (untuk Percakapan) dan Tiket.
- RBAC lima peran bawaan template tidak dipakai, karena penggunanya hanya satu superadmin. Email
  superadmin ditentukan backend dari env, bukan dari daftar bawaan template.
- Halaman baru ULTIWA: Ringkasan, Percakapan, Nomor, Usaha, Bank Jawaban, Latihan & Ujian, Grup,
  Report, dan Pengaturan (mode jalur, mode usaha, Kirim, provider AI, nomor pemilik).
- Pembaruan langsung untuk kotak masuk dan status nomor memakai websockets Laravel Rust. Kalau di
  VM MUSE ternyata tidak jalan lewat tunnel, polling tiap beberapa detik dipakai sebagai cadangan.

### 9.5 MCP server ULTIWA (permintaan pemilik)
ULTIWA menyediakan MCP server, supaya Claude (Claude Code atau connector claude.ai) bisa membaca dan
mengoperasikan ULTIWA. Polanya sama dengan MCP Komunitas AI dan Etour milik pemilik.

- **Alamat:** `POST /mcp`, dengan transport Streamable HTTP tanpa sesi. Disajikan binary yang sama.
- **Otentikasi:** token MCP dibuat dan dicabut dari panel (Pengaturan → Kunci API). Di DB yang
  disimpan hanya hash-nya, dan token utuh hanya tampil sekali saat dibuat. Setiap token punya cakupan
  `baca` atau `baca+ubah`.
- **Tool baca:**
  - `ringkasan`
  - `daftar_nomor` (jalur dan status)
  - `daftar_usaha`
  - `daftar_percakapan`
  - `baca_percakapan` (nomor pelanggan disamarkan)
  - `cari_bank`
  - `daftar_grup`
  - `daftar_report` (draf, menunggu, terkirim)
  - `baca_report`
  - `hasil_latihan`
- **Tool ubah:**
  - `kirim_balasan` (patuh jendela 24 jam di jalur official)
  - `jeda_bot` / `lanjutkan_bot` per chat
  - `ubah_bank` / `tambah_bank`
  - `setujui_report` / `tolak_report` (posting ke grup tetap hanya lewat persetujuan ini)
  - `mulai_latihan`
- Setiap panggilan tool ubah tercatat di Jejak audit atas nama token. Tool ubah yang mengirim pesan
  atau memposting ke grup wajib diisi `alasan`.
- **Tidak lewat MCP:** membaca atau mengganti rahasia (key Kirim, key AI, token MCP lain, sesi WA),
  menambah atau menghapus nomor, mengganti mode jalur atau mode usaha, dan menyalakan auto-reply.
  Semua itu hanya bisa lewat panel.
- **Implementasi (keputusan penyusun):** Laravel Rust belum punya modul MCP. Pilihan pertama adalah
  crate resmi `rmcp` (Rust MCP SDK, transport Streamable HTTP di atas Axum) yang dipasang ke router
  Laravel Rust. Kalau tidak bisa dipasang, JSON-RPC MCP ditulis langsung di handler biasa
  (`initialize`, `tools/list`, `tools/call`). Ini ikut diuji di spike.
- Tool MCP memanggil layanan yang sama dengan JSON API panel, jadi aturannya tidak dobel.

## 10. Keputusan yang diambil penyusun (pemilik boleh koreksi)

- Mode jalur dan mode usaha berupa pengaturan global di panel, bukan pengaturan per usaha.
- Database SQLite. MariaDB tidak dipakai, karena Laravel Rust hanya menyebut MySQL dan dukungan
  MariaDB belum pasti.
- Lihat 9.4 untuk cara ozorapanel disambungkan: SPA statis + driver `rest`, bukan Inertia.
- Nomor pelanggan disamarkan secara bawaan (`62815****930`).
- Draf report grup dikirim ke WA pemilik lewat nomor unofficial yang merekam grup itu.
- Provider AI memakai format OpenAI-compatible (base URL + key), seperti 9router di OSC.
- Gateway hanya mendengar 127.0.0.1 dan tidak pernah dibuka ke publik.

## 11. Diserahkan ke pembangun

- Skema tabel, tata letak halaman, dan empty state.
- Cara Kirim menampilkan daftar nomor dari API key, dan apakah URL webhook bisa didaftarkan lewat API
  atau harus manual di panel Kirim (dicek ke dokumentasi Kirim saat spike).
- Format template report grup dan cara mengedit template itu di panel.
- Strategi test: feature test Laravel Rust untuk inti, dan test gateway dengan socket WA palsu.

## 12. Pertanyaan terbuka

- Domain publik ULTIWA di VPS. Kalau tidak ditentukan, diberi subdomain baru dan tidak mengambil
  asisten.ozolab.id selama OSC masih hidup.
