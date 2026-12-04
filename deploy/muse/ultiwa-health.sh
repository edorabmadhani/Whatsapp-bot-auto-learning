#!/usr/bin/env bash
# ultiwa-health.sh — cek kesehatan ULTIWA (dipakai hook ultiwa-health).
# Murah & idempotent. Keluar 0 dan diam bila sehat; keluar 1 + baris
# "MATI: ..." bila ada yang mati, supaya hook membangunkan agen hanya
# saat benar-benar ada masalah.
DEPLOY="${ULTIWA_DEPLOY:-/home/hatch/workspace/ultiwa-deploy}"
gagal=0
if ! bash "$DEPLOY/ultiwa-ctl.sh" status web 2>/dev/null | grep -q "web: loop"; then
  echo "MATI: loop web ULTIWA tidak jalan"; gagal=1
fi
kode="$(curl -s -o /dev/null -w '%{http_code}' --max-time 5 http://127.0.0.1:9010/up 2>/dev/null)"
if [ "$kode" != "200" ]; then
  echo "MATI: http://127.0.0.1:9010/up -> ${kode:-tidak terjangkau}"; gagal=1
fi
if [ ! -f "$DEPLOY/data/storage/app/ultiwa.sqlite" ]; then
  echo "MATI: berkas sqlite ULTIWA tidak ada"; gagal=1
fi
# Cek publik hanya bila URL publik sudah diatur (subdomain dari pemilik).
if [ -n "${ULTIWA_PUBLIC_URL:-}" ]; then
  kode2="$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 "${ULTIWA_PUBLIC_URL}/up" 2>/dev/null)"
  if [ "$kode2" != "200" ]; then
    echo "MATI: ${ULTIWA_PUBLIC_URL}/up -> ${kode2:-tidak terjangkau}"; gagal=1
  fi
fi
[ "$gagal" = "0" ] && echo "SEHAT: ULTIWA web + /up 200 + sqlite ada"
exit "$gagal"
