#!/usr/bin/env bash
# watchdog-container.sh — pulihkan container ULTIWA + tunnel Cloudflare (Fase 5).
# Dijalankan tiap 1 menit oleh timer systemd (lihat ultiwa-ops.units.md) dan
# sekali saat boot VM. Hanya menyentuh container ULTIWA sendiri.
#
# Env:
#   ULTIWA_RUNTIME         podman (default) | docker
#   ULTIWA_APP_CONTAINER   default ultiwa
#   ULTIWA_TUNNEL_CONTAINER default cloudflared-ultiwa  (kosong = lewati tunnel)
#   ULTIWA_LOCAL_URL       default http://127.0.0.1:9010
#   ULTIWA_TUNNEL_METRICS  default http://127.0.0.1:20242/metrics
#   ULTIWA_STATE_DIR       default ~/.local/state/ultiwa-ops
#   ULTIWA_ALERT_WEBHOOK   opsional, dipanggil saat watchdog melakukan restart
#   ULTIWA_DRY_RUN=1       hanya cetak tindakan (untuk uji)
#
# Aturan: container mati -> start. Container hidup tapi /up bukan 200 dua
# cek berturut -> restart app. Tunnel ha_connections=0 dua cek berturut ->
# restart tunnel saja. Maks 3 restart per komponen per jam (cegah loop liar;
# lewat itu hanya alert).
set -uo pipefail
RT="${ULTIWA_RUNTIME:-podman}"
APP="${ULTIWA_APP_CONTAINER:-ultiwa}"
TUN="${ULTIWA_TUNNEL_CONTAINER-cloudflared-ultiwa}"
LOCAL="${ULTIWA_LOCAL_URL:-http://127.0.0.1:9010}"
METRIK="${ULTIWA_TUNNEL_METRICS:-http://127.0.0.1:20242/metrics}"
STATE="${ULTIWA_STATE_DIR:-$HOME/.local/state/ultiwa-ops}"
mkdir -p "$STATE"
LOG="$STATE/watchdog.log"
log() { echo "$(date '+%F %T') $*" >> "$LOG"; echo "$*"; }

aksi() {
  if [ "${ULTIWA_DRY_RUN:-0}" = "1" ]; then log "[dry-run] $RT $*"; return 0; fi
  "$RT" "$@" >/dev/null 2>&1
}

jalan() { [ "$("$RT" inspect -f '{{.State.Running}}' "$1" 2>/dev/null)" = "true" ]; }
ada() { "$RT" inspect "$1" >/dev/null 2>&1; }

# Batasi restart: maks 3 per jam per nama.
boleh_restart() {
  local f="$STATE/restart-$1" now; now=$(date +%s)
  touch "$f"
  awk -v n="$now" '$1 > n-3600' "$f" > "$f.tmp"; mv "$f.tmp" "$f"
  [ "$(wc -l < "$f")" -lt 3 ] || return 1
  echo "$now" >> "$f"
}

# Hitung kegagalan berturut-turut (file counter).
gagal_berturut() { # gagal_berturut <nama> <ok|gagal>
  local f="$STATE/gagal-$1" n=0
  [ -f "$f" ] && n="$(cat "$f")"
  if [ "$2" = "ok" ]; then n=0; else n=$((n+1)); fi
  echo "$n" > "$f"; echo "$n"
}

beritahu() {
  log "$1"
  if [ -n "${ULTIWA_ALERT_WEBHOOK:-}" ]; then
    curl -s -o /dev/null --max-time 10 -X POST --data-urlencode "text=$1" "$ULTIWA_ALERT_WEBHOOK" || true
  fi
}

pulihkan() { # pulihkan <container> <alasan> <start|restart>
  local c="$1" alasan="$2" cmd="$3"
  if ! boleh_restart "$c"; then beritahu "ULTIWA WATCHDOG: $c butuh $cmd ($alasan) tapi sudah 3x/jam — perlu tindakan manual"; return 1; fi
  if aksi "$cmd" "$c"; then beritahu "ULTIWA WATCHDOG: $cmd $c ($alasan)"; else beritahu "ULTIWA WATCHDOG: $cmd $c GAGAL ($alasan)"; return 1; fi
}

# 1. App container.
if ! ada "$APP"; then
  beritahu "ULTIWA WATCHDOG: container $APP tidak ada (perlu deploy ulang)"
elif ! jalan "$APP"; then
  pulihkan "$APP" "tidak berjalan" start
else
  kode="$(curl -s -o /dev/null -w '%{http_code}' --max-time 5 "$LOCAL/up" 2>/dev/null)"
  if [ "$kode" = "200" ]; then gagal_berturut app ok >/dev/null
  else
    n="$(gagal_berturut app gagal)"
    log "app: $LOCAL/up -> ${kode:-tak terjangkau} (gagal ke-$n)"
    if [ "$n" -ge 2 ]; then pulihkan "$APP" "/up ${kode:-timeout} dua cek berturut" restart; echo 0 > "$STATE/gagal-app"; fi
  fi
fi

# 2. Tunnel.
if [ -n "$TUN" ]; then
  if ! ada "$TUN"; then
    beritahu "ULTIWA WATCHDOG: container tunnel $TUN tidak ada"
  elif ! jalan "$TUN"; then
    pulihkan "$TUN" "tidak berjalan" start
  else
    ha="$(curl -s --max-time 5 "$METRIK" 2>/dev/null | awk '/^cloudflared_tunnel_ha_connections /{print $2}' | head -n1)"
    if [ -n "$ha" ] && [ "${ha%.*}" -ge 1 ] 2>/dev/null; then gagal_berturut tunnel ok >/dev/null
    else
      n="$(gagal_berturut tunnel gagal)"
      log "tunnel: ha_connections=${ha:-tak terbaca} (gagal ke-$n)"
      if [ "$n" -ge 2 ]; then pulihkan "$TUN" "ha_connections=0 dua cek berturut" restart; echo 0 > "$STATE/gagal-tunnel"; fi
    fi
  fi
fi
exit 0
