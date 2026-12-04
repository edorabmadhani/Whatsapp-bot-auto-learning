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
# Cek publik: pakai ULTIWA_PUBLIC_URL bila diatur, selain itu baca APP_URL
# dari data/.env — hanya yang https:// (URL lokal 127.0.0.1 sudah dicek).
PUBLIK="${ULTIWA_PUBLIC_URL:-}"
if [ -z "$PUBLIK" ] && [ -f "$DEPLOY/data/.env" ]; then
  PUBLIK="$(grep -E '^APP_URL=https://' "$DEPLOY/data/.env" | tail -1 | cut -d= -f2-)"
fi
if [ -n "$PUBLIK" ]; then
  kode2="$(curl -s -o /dev/null -w '%{http_code}' --max-time 10 "${PUBLIK}/up" 2>/dev/null)"
  if [ "$kode2" != "200" ]; then
    echo "MATI: ${PUBLIK}/up -> ${kode2:-tidak terjangkau}"; gagal=1
  fi
fi
[ "$gagal" = "0" ] && echo "SEHAT: ULTIWA web + /up 200 + sqlite ada"
exit "$gagal"
