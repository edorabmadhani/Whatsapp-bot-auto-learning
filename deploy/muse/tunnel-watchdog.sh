#!/usr/bin/env bash
# tunnel-watchdog.sh — pengawas kesehatan tunnel ULTIWA (host-side).
#
# tunnel-loop.sh hanya menghidupkan proses yang MATI. Watchdog ini menutup
# celah berikutnya: proses HIDUP TAPI RUSAK (pola insiden DANWA 2026-12-02).
#
# Tiap 60 detik baca metrik cloudflared ULTIWA (127.0.0.1:20242):
# cloudflared_tunnel_ha_connections = 0 pada 2 cek berurutan berarti tunnel
# putus walau proses hidup -> matikan HANYA cloudflared ULTIWA (dicocokkan
# dari /proc/<pid>/cmdline: memuat "--metrics 127.0.0.1:20242"), lalu
# tunnel-loop.sh menyalakannya lagi dalam 5 detik dengan keadaan bersih.
# cloudflared DANWA (metrik 20241, tanpa pola 20242) TIDAK PERNAH disentuh.
# mini-dns dan edge-forwarder dipakai bersama DANWA — juga tidak disentuh.
#
# Satu instance saja: flock di run/tunnel-watchdog.lock; instance kedua
# langsung keluar, jadi start-ultiwa.sh aman memanggilnya berulang.
DEPLOY=/home/hatch/workspace/ultiwa-deploy
LOG="$DEPLOY/logs/tunnel-watchdog.log"
mkdir -p "$DEPLOY/run" "$DEPLOY/logs"
exec 9>"$DEPLOY/run/tunnel-watchdog.lock"
flock -n 9 || exit 0

ts() { date -Is; }
wlog() { echo "[$(ts)] $*" >> "$LOG"; }

matikan_cloudflared_ultiwa() {
  local pid c
  for pid in $(ls /proc | grep -E '^[0-9]+$'); do
    [ -r "/proc/$pid/cmdline" ] || continue
    c="$(tr '\0' ' ' < "/proc/$pid/cmdline" 2>/dev/null)" || continue
    case "$c" in
      *"--metrics 127.0.0.1:20242"*) kill "$pid" 2>/dev/null && wlog "cloudflared ULTIWA pid $pid dimatikan (ha=0)" ;;
    esac
  done
}

wlog "watchdog tunnel ULTIWA mulai (pid $$)"
zero_count=0
prev=""
while true; do
  ha="$(curl -s --max-time 5 http://127.0.0.1:20242/metrics 2>/dev/null | awk '/^cloudflared_tunnel_ha_connections /{print $2}')"
  if [ -z "$ha" ]; then
    if [ "$prev" != "metrics-mati" ]; then
      wlog "metrik 20242 tidak terbaca (cloudflared mati?) — loop penjaga yang menangani"
      prev="metrics-mati"
    fi
    zero_count=0
  elif [ "$ha" = "0" ]; then
    zero_count=$((zero_count + 1))
    wlog "ha_connections=0 (cek ke-$zero_count)"
    if [ "$zero_count" -ge 2 ]; then
      wlog "TUNNEL MATI walau proses hidup — matikan cloudflared ULTIWA agar loop me-restart bersih"
      matikan_cloudflared_ultiwa
      zero_count=0
      sleep 20
    fi
    prev="nol"
  else
    if [ "$prev" != "sehat" ]; then wlog "ha_connections=$ha — tunnel sehat"; fi
    prev="sehat"
    zero_count=0
  fi
  sleep 60
done
