# Otomasi ULTIWA di VM MUSE

Dua lapis penjaga, meniru pola DANWA yang terbukti:

## 1. Hook `ultiwa-health` (tiap 60 detik)

- Perintah: `bash /home/hatch/workspace/ultiwa-deploy/ultiwa-health.sh`
- Skrip keluar 0 + diam/sehat → tidak ada tindakan.
- Skrip keluar 1 → agen menjalankan `start-ultiwa.sh` (idempotent; loop
  yang masih hidup dilewati berkat kunci flock), lalu memverifikasi
  `ultiwa-ctl.sh status` + `curl http://127.0.0.1:9010/up`.
- Bila start gagal dua kali berturut-turut → laporkan ke pemilik lewat
  WhatsApp (nomor pemilik dari Pengaturan ULTIWA), jangan mengulang diam-diam.

## 2. Cron `ultiwa-watchdog` (tiap 20 menit)

- Menjalankan `ultiwa-health.sh`; khusus memeriksa kasus "proses hidup
  tapi rusak": loop ada tetapi `/up` bukan 200 pada dua cek berurutan →
  `ultiwa-ctl.sh restart web`, tunggu 10 detik, verifikasi ulang.
- Merotasi log >5 MB di `~/workspace/ultiwa-deploy/logs/` (copytruncate;
  log tidak pernah ditimpa utuh — append-only demi bukti forensik).
- Sekali sehari: cadangkan `data/storage/app/ultiwa.sqlite` ke
  `data/cadangan/ultiwa-<tanggal>.sqlite` (rotasi 14 berkas).

## Catatan gateway (Rencana 3)

- Layanan `gateway` (Node + Baileys) jalan di bawah service-loop seperti
  layanan lain; kendali hanya lewat `ultiwa-ctl.sh`. Gateway hanya mendengar
  127.0.0.1:13716 dan memakai `GATEWAY_TOKEN` dari `data/.env` (tidak pernah
  dicetak ke log/chat).
- `ultiwa-health.sh` juga memeriksa loop gateway + `GET /sehat` lokal, dan
  merangkum status nomor dari `data/wa-status/*.json`. Nomor yang berstatus
  `qr`/`needs-manual` >30 menit hanya menghasilkan baris `PERHATIAN:` untuk
  dilaporkan ke pemilik — agen TIDAK me-restart gateway/nomor karenanya
  (restart paksa pada penolakan 405 dilarang, PRD §6).
- Nomor DANWA tidak boleh pernah ditautkan ke gateway ULTIWA (penjaga 422 di
  panel + penolakan di gateway).

## Catatan tunnel

mini-dns (127.0.0.2:53) dan edge-forwarder (127.0.0.1:7844) BERBAGI dengan
DANWA — watchdog ULTIWA tidak menyentuhnya. cloudflared ULTIWA (metrik
127.0.0.1:20242) aktif hanya setelah pemilik memberi token tunnel +
subdomain; sebelum itu cek publik dilewati.

cloudflared ULTIWA WAJIB jalan di dalam chroot DANWA (rootfs), sama seperti
cloudflared DANWA: DNS host/sandbox SERVFAIL untuk SRV argotunnel sehingga
cloudflared di host mati di edge discovery. Token disalin start-ultiwa.sh
ke rootfs/etc/cloudflared-token-ultiwa (chmod 600, di luar repo).
`tunnel-watchdog.sh` (dinyalakan start-ultiwa.sh, ber-flock) membaca
metrik 20242 tiap 60 detik: ha_connections=0 dua kali berurutan -> hanya
cloudflared ULTIWA yang dimatikan agar loop me-restart bersih.
