# Runbook ULTIWA — VM MUSE (keadaan final, Rencana 7)

ULTIWA live di **https://chat.ozolab.id**. Satu binary Laravel Rust (musl statis) + SPA ozorapanel + gateway Node/Baileys, dijaga skrip supervisor, publik lewat Cloudflare tunnel. Pola meniru DANWA, tanpa chroot PHP/MariaDB.

## Tata letak pasang (`~/workspace/ultiwa-deploy/`)

```
bin/ultiwa            binary (diganti hanya saat layanan berhenti)
public/               hasil build panel (SPA)
gateway/              source gateway (server.js + lib/, tanpa node_modules)
data/                 .env, storage/ (SQLite), wa-credentials/, wa-status/, cadangan/
logs/                 log append-only semua layanan (rotasi 5 MB oleh watchdog)
run/                  pidfile + flock service-loop
start-ultiwa.sh       SATU-SATUNYA pintu masuk (idempotent)
ultiwa-ctl.sh         status|stop|restart [web worker scheduler gateway cloudflared]
ultiwa-health.sh      cek kesehatan (dipakai hook 60 dtk + cron watchdog 20 mnt)
```

## Pasang dari nol

1. Build di repo: `scripts/build-linux.sh` → `dist/ultiwa-linux-x86_64.tar.gz` (binary + public + gateway source + deploy scripts).
2. Ekstrak ke `~/workspace/ultiwa-deploy/`: binary ke `bin/ultiwa`, `public/`, `gateway/`, skrip `deploy/muse/*.sh` ke root deploy.
3. Buat `data/.env` dari `app/.env.example`: `APP_URL=https://chat.ozolab.id`, `APP_KEY`, `ULTIWA_SUPERADMIN_EMAIL`, `GOOGLE_CLIENT_ID/SECRET`, `DATABASE_URL`/path SQLite di `data/storage`, token tunnel Cloudflare di `data/cloudflared-token.txt`, `GATEWAY_TOKEN` acak.
   - **GOOGLE_REDIRECT_URI** harus persis `https://chat.ozolab.id/auth/google/callback` dan terdaftar di Google Cloud Console.
   - **GATEWAY_TOKEN_FILE**: layanan gateway dijalankan dengan env `GATEWAY_TOKEN_FILE=$DATA/.env` — gateway membaca token bersama dari file itu; jangan cetak isinya ke log/chat.
4. `./bin/ultiwa migrate` (deploy juga menjalankan migrate setiap ganti binary — migrasi tertanam di binary, aman diulang).
5. `bash start-ultiwa.sh` — urutan: env proxy tanpa auth → tunnel (cloudflared ULTIWA sendiri, metrik 20242; mini-dns + edge-forwarder BERBAGI dengan DANWA) → web/worker/scheduler/gateway di bawah `service-loop.sh` (flock + pidfile, restart 5 dtk).
6. Verifikasi: `curl https://chat.ozolab.id/up` → 200; login Google; `ultiwa-ctl.sh status`.

## Operasi harian

- Kendali layanan HANYA lewat `ultiwa-ctl.sh` — jangan `pkill -f` (pernah mematikan shell agen sendiri di DANWA).
- Ganti binary: `ultiwa-ctl.sh stop` → salin binary+public+gateway baru → `./bin/ultiwa migrate` → `ultiwa-ctl.sh restart`.
- Penjaga otomatis: hook `ultiwa-health` (60 dtk) + cron `ultiwa-watchdog` (20 mnt) — rincian di `AUTOMATION.md`. Watchdog tunnel memantau `ha_connections` cloudflared.
- Nomor WA `qr`/`needs-manual` lama = lapor ke pemilik, JANGAN restart paksa (penolakan 405; PRD §6). Nomor DANWA tidak boleh ditautkan ke ULTIWA (428).

## Peta fitur per rencana

| Rencana | Fitur |
|---|---|
| 1 | Login Google 1 superadmin, Pengaturan, token MCP + tool `ringkasan`, paket pasang |
| 2 | Usaha, nomor official (Kirim), jalur, Percakapan, webhook + sinkron Kirim, jendela 24 jam |
| 3 | Gateway Baileys: nomor unofficial QR/pairing, status per nomor, grup list/kirim-grup |
| 4 | Auto-reply (handoff/bank ≥80%/AI), bank jawaban, sumber data, provider AI (API key + slot OAuth), fungsi AI |
| 5 | Latihan & ujian (siswa/juri), usulan bank |
| 6 | Grup direkam, report harian DRAF-first — posting HANYA lewat persetujuan |
| 7 | Ringkasan (beranda), MCP lengkap 18 tool + jejak audit `jejak_mcp`, panel bebas demo, paket rilis |

## MCP

`POST /mcp` (Streamable HTTP tanpa sesi, JSON-RPC manual). Token dibuat/dicabut di panel **Kunci API** (hash SHA-256 di DB, token utuh tampil sekali). Cakupan `baca` / `baca+ubah`; token baca memanggil tool ubah → error `-32001`. `kirim_balasan` dan `setujui_report` wajib argumen `alasan`. Semua panggilan tercatat di tabel `jejak_mcp` (argumen ringkas, nomor tersamar). Tool TIDAK tersedia untuk: rahasia, tambah/hapus nomor, mode jalur/usaha, menyalakan auto-reply (§9.5).

## VPS (Docker)

`deploy/vps/compose.yaml`: layanan `web`, `worker`, `scheduler`, `gateway` + volume `data/`. Port web hanya 127.0.0.1:9010, nginx host di depan. **Belum teruji runtime** (tidak ada Docker di VM MUSE) — compose sudah dicek koheren secara statis; uji pertama di VPS milik pemilik.
