#!/usr/bin/env bash
# backup-offsite.sh — enkripsi arsip backup lalu unggah ke tujuan offsite
# yang dikonfigurasi pemilik. Tujuan BELUM diputuskan pemilik: tanpa
# konfigurasi skrip hanya membuat salinan terenkripsi lokal dan melapor
# jelas bahwa itu BELUM offsite.
#
# Env:
#   ULTIWA_BACKUP_DIR       folder arsip backup-ultiwa.sh (wajib)
#   ULTIWA_OFFSITE_PASSPHRASE_FILE  berkas passphrase enkripsi (600, wajib
#                           untuk enkripsi; jangan taruh passphrase di env/argumen)
#   ULTIWA_OFFSITE_CMD      perintah unggah pemilik, menerima path arsip
#                           terenkripsi sebagai argumen terakhir, mis.
#                           "rclone copyto --config /path/rclone.conf" tidak
#                           cukup: sertakan tujuan di perintah, contoh:
#                           ULTIWA_OFFSITE_CMD="rclone copy" + ULTIWA_OFFSITE_DEST
#   ULTIWA_OFFSITE_DEST     tujuan untuk ULTIWA_OFFSITE_CMD (mis. remote:bucket/)
#   ULTIWA_OFFSITE_URL      alternatif: URL PUT https (curl -T) tujuan pemilik
set -euo pipefail
umask 077
BACKUP="${ULTIWA_BACKUP_DIR:-}"
[ -n "$BACKUP" ] || { echo "ULTIWA_BACKUP_DIR wajib diisi" >&2; exit 2; }
ARSIP="$(ls -1 "$BACKUP"/ultiwa-backup-*.tar.gz 2>/dev/null | sort | tail -1 || true)"
[ -n "$ARSIP" ] || { echo "tidak ada arsip backup di $BACKUP" >&2; exit 3; }
command -v openssl >/dev/null || { echo "openssl tidak ada" >&2; exit 3; }

TERENKRIPSI="$ARSIP.enc"
if [ -n "${ULTIWA_OFFSITE_PASSPHRASE_FILE:-}" ]; then
  [ -f "$ULTIWA_OFFSITE_PASSPHRASE_FILE" ] || { echo "berkas passphrase tidak ada" >&2; exit 3; }
  openssl enc -aes-256-cbc -pbkdf2 -salt \
    -in "$ARSIP" -out "$TERENKRIPSI.tmp" \
    -pass "file:$ULTIWA_OFFSITE_PASSPHRASE_FILE"
  chmod 600 "$TERENKRIPSI.tmp"
  mv "$TERENKRIPSI.tmp" "$TERENKRIPSI"
  echo "OK terenkripsi: $TERENKRIPSI"
else
  echo "PERINGATAN: ULTIWA_OFFSITE_PASSPHRASE_FILE belum diisi; enkripsi dilewati." >&2
  TERENKRIPSI="$ARSIP"
fi

if [ -n "${ULTIWA_OFFSITE_CMD:-}" ]; then
  # Perintah + tujuan sepenuhnya milik/konfigurasi pemilik.
  $ULTIWA_OFFSITE_CMD "$TERENKRIPSI" "${ULTIWA_OFFSITE_DEST:-}"
  echo "OK offsite terkirim lewat ULTIWA_OFFSITE_CMD"
elif [ -n "${ULTIWA_OFFSITE_URL:-}" ]; then
  curl -fsS -T "$TERENKRIPSI" "$ULTIWA_OFFSITE_URL" >/dev/null
  echo "OK offsite terkirim lewat ULTIWA_OFFSITE_URL"
else
  echo "BELUM OFFSITE: tujuan offsite belum dikonfigurasi pemilik (ULTIWA_OFFSITE_CMD/URL kosong). Salinan di atas masih lokal." >&2
  exit 4
fi
