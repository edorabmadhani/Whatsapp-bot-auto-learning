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
# Gateway unofficial (Rencana 3): loop + /sehat lokal.
if ! bash "$DEPLOY/ultiwa-ctl.sh" status gateway 2>/dev/null | grep -q "gateway: loop"; then
  echo "MATI: loop gateway ULTIWA tidak jalan"; gagal=1
fi
kode_gw="$(curl -s -o /dev/null -w '%{http_code}' --max-time 5 http://127.0.0.1:13716/sehat 2>/dev/null)"
if [ "$kode_gw" != "200" ]; then
  echo "MATI: http://127.0.0.1:13716/sehat -> ${kode_gw:-tidak terjangkau}"; gagal=1
fi
# Ringkasan status nomor dari berkas status gateway. Nomor yang terlalu lama
# di qr/needs-manual hanya DILAPORKAN (baris PERHATIAN) — tidak me-restart
# apa pun dan tidak mengubah status kesehatan layanan (PRD §9.3).
if [ -d "$DEPLOY/data/wa-status" ]; then
  python3 - "$DEPLOY/data/wa-status" <<'PY' || true
import glob, json, sys, time
sekarang = time.time() * 1000
for berkas in sorted(glob.glob(sys.argv[1] + "/*.json")):
    try:
        d = json.load(open(berkas))
    except Exception:
        continue
    if d.get("status") in ("qr", "needs-manual") and sekarang - (d.get("sejak") or sekarang) > 30 * 60 * 1000:
        print(f"PERHATIAN: nomor {d.get('nomor')} berstatus {d.get('status')} lebih dari 30 menit — perlu tindakan pemilik, JANGAN restart paksa")
PY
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
[ "$gagal" = "0" ] && echo "SEHAT: ULTIWA web + gateway + /up 200 + sqlite ada"
exit "$gagal"
