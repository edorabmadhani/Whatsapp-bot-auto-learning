#!/usr/bin/env bash
# monitor-ultiwa.sh — pemantauan ULTIWA + alert ke pemilik (Fase 5).
# Keluar 0 = semua sehat, 1 = ada ALERT. Aman dijalankan tiap 5 menit (timer).
#
# Env (semua opsional):
#   ULTIWA_DATA_DIR       folder data (sqlite, disk)             (default: lewati cek DB/disk)
#   ULTIWA_BACKUP_DIR     folder arsip backup                    (default: lewati umur backup)
#   ULTIWA_LOCAL_URL      default http://127.0.0.1:9010
#   ULTIWA_GATEWAY_URL    default http://127.0.0.1:13716
#   ULTIWA_PUBLIC_URL     mis. https://chat.pwt.ai.id (cek lewat tunnel)
#   ULTIWA_STATE_DIR      default ~/.local/state/ultiwa-ops (alert.log + status terakhir)
#   ULTIWA_ALERT_WEBHOOK  URL POST (teks) untuk alert; tanpa ini alert hanya ke alert.log + stdout
#   ULTIWA_DISK_MAKS_PERSEN (85)  ULTIWA_ANTREAN_MAKS (500)  ULTIWA_ERROR_MAKS_PER_JAM (20)
#   ULTIWA_BACKUP_MAKS_JAM (30)
# Alert dikirim saat status berubah (sehat->masalah, masalah->pulih) atau tiap
# 6 jam bila masalah bertahan — bukan tiap run. Isi alert tidak memuat rahasia.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
LOCAL="${ULTIWA_LOCAL_URL:-http://127.0.0.1:9010}"
GATEWAY="${ULTIWA_GATEWAY_URL:-http://127.0.0.1:13716}"
PUBLIK="${ULTIWA_PUBLIC_URL:-}"
DATA="${ULTIWA_DATA_DIR:-}"
BACKUP="${ULTIWA_BACKUP_DIR:-}"
STATE="${ULTIWA_STATE_DIR:-$HOME/.local/state/ultiwa-ops}"
DISK_MAKS="${ULTIWA_DISK_MAKS_PERSEN:-85}"
ANTREAN_MAKS="${ULTIWA_ANTREAN_MAKS:-500}"
ERROR_MAKS="${ULTIWA_ERROR_MAKS_PER_JAM:-20}"
BACKUP_JAM="${ULTIWA_BACKUP_MAKS_JAM:-30}"
mkdir -p "$STATE"; chmod 700 "$STATE" 2>/dev/null || true

MASALAH=()
http() { curl -s -o /dev/null -w '%{http_code}' --max-time "${2:-5}" "$1" 2>/dev/null; }
tambah() { MASALAH+=("$1"); }

# 1. Web + gateway + tunnel publik.
k="$(http "$LOCAL/up")";            [ "$k" = "200" ] || tambah "web $LOCAL/up -> ${k:-tak terjangkau}"
k="$(http "$GATEWAY/sehat")";       [ "$k" = "200" ] || tambah "gateway $GATEWAY/sehat -> ${k:-tak terjangkau}"
if [ -n "$PUBLIK" ]; then
  k="$(http "$PUBLIK/up" 10)";      [ "$k" = "200" ] || tambah "publik $PUBLIK/up -> ${k:-tak terjangkau} (tunnel?)"
fi

# 2. Disk.
if [ -n "$DATA" ] && [ -d "$DATA" ]; then
  pakai="$(df -P "$DATA" | awk 'NR==2{gsub("%","",$5); print $5}')"
  if [ -n "$pakai" ] && [ "$pakai" -ge "$DISK_MAKS" ]; then tambah "disk $DATA ${pakai}% (batas ${DISK_MAKS}%)"; fi
fi

# 3. DB: integritas ringan, antrean jobs, lonjakan log error (baca-saja).
DB="${DATA:+$DATA/storage/app/ultiwa.sqlite}"
if [ -n "$DB" ]; then
  if [ ! -f "$DB" ]; then
    tambah "berkas sqlite tidak ada ($DB)"
  elif command -v python3 >/dev/null; then
    q() { python3 "$HERE/sqlq.py" scalar "$DB" "$1" ro 2>/dev/null; }
    [ "$(python3 "$HERE/sqlq.py" check "$DB" quick 2>/dev/null)" = "ok" ] || tambah "sqlite quick_check tidak ok"
    n="$(q 'select count(*) from jobs' || true)"
    if [ -n "${n:-}" ] && [ "$n" -gt "$ANTREAN_MAKS" ]; then tambah "antrean jobs menumpuk: $n (batas $ANTREAN_MAKS)"; fi
    n="$(q "select count(*) from log_error where level='error' and datetime(dibuat_pada) >= datetime('now','-60 minutes')" || true)"
    if [ -n "${n:-}" ] && [ "$n" -gt "$ERROR_MAKS" ]; then tambah "log error: $n dalam 60 menit (batas $ERROR_MAKS)"; fi
  fi
fi

# 4. Umur backup terakhir.
if [ -n "$BACKUP" ]; then
  terbaru="$(ls -1t "$BACKUP"/ultiwa-backup-*.tar.gz 2>/dev/null | head -n1)"
  if [ -z "$terbaru" ]; then
    tambah "belum ada arsip backup di $BACKUP"
  else
    umur=$(( ( $(date +%s) - $(stat -c %Y "$terbaru") ) / 3600 ))
    if [ "$umur" -gt "$BACKUP_JAM" ]; then tambah "backup terakhir ${umur} jam lalu (batas ${BACKUP_JAM})"; fi
  fi
fi

# --- Laporan + alert hanya saat perubahan ---------------------------------
STATUS_LAMA="$(cat "$STATE/status" 2>/dev/null || echo SEHAT)"
SEKARANG=$(date +%s)
TERAKHIR=$(cat "$STATE/alert-terakhir" 2>/dev/null || echo 0)
if [ "${#MASALAH[@]}" -eq 0 ]; then
  echo "SEHAT"
  if [ "$STATUS_LAMA" != "SEHAT" ]; then pesan="ULTIWA PULIH: semua pemeriksaan sehat"; kirim=1; else kirim=0; fi
  echo SEHAT > "$STATE/status"; rc=0
else
  RINGKAS="$(printf '%s; ' "${MASALAH[@]}")"
  echo "ALERT: $RINGKAS"
  pesan="ULTIWA ALERT: $RINGKAS"
  if [ "$STATUS_LAMA" = "SEHAT" ] || [ $((SEKARANG - TERAKHIR)) -ge 21600 ]; then kirim=1; else kirim=0; fi
  echo MASALAH > "$STATE/status"; rc=1
fi
if [ "$kirim" = "1" ]; then
  echo "$(date '+%F %T') $pesan" >> "$STATE/alert.log"
  echo "$SEKARANG" > "$STATE/alert-terakhir"
  if [ -n "${ULTIWA_ALERT_WEBHOOK:-}" ]; then
    curl -s -o /dev/null --max-time 10 -X POST --data-urlencode "text=$pesan" "$ULTIWA_ALERT_WEBHOOK" || true
  fi
fi
exit "$rc"
