#!/usr/bin/env bash
# start-ultiwa.sh — nyalakan seluruh tumpukan ULTIWA di VM MUSE (idempotent).
# Aman dipanggil berulang: layanan aplikasi dijaga service-loop.sh (kunci
# flock + pidfile), BUKAN pgrep teks. Komponen tunnel (mini-dns,
# edge-forwarder) BERBAGI dengan DANWA (PRD §9.3) — hanya dinyalakan bila
# portnya belum mendengar, itu pun di bawah kunci flock milik ULTIWA.
set -u
DEPLOY="${ULTIWA_DEPLOY:-/home/hatch/workspace/ultiwa-deploy}"
DANWA=/home/hatch/workspace/danwa-deploy
RUN="$DEPLOY/run"; LOGS="$DEPLOY/logs"; DATA="$DEPLOY/data"
mkdir -p "$RUN" "$LOGS" "$DATA/storage/app" "$DATA/storage/logs" "$DATA/wa-credentials"
ts() { date -Is; }
log() { echo "[$(ts)] $*" | tee -a "$LOGS/start-ultiwa.log"; }

# --- 1. egress-proxy.env: token proxy per-sesi runtime BEROTASI (407 bila
# basi). Simpan bentuk TANPA userinfo (proxy menerima CONNECT tanpa auth
# dari dalam sandbox — terbukti di DANWA). Env pemanggil kosong -> file
# lama dipertahankan, jangan ditimpa kosong.
if [ -n "${HTTPS_PROXY:-}${https_proxy:-}" ]; then
  python3 - "$DEPLOY/egress-proxy.env" <<'PY'
import os, sys
from urllib.parse import urlsplit, urlunsplit
raw = os.environ.get("HTTPS_PROXY") or os.environ.get("https_proxy") or ""
u = urlsplit(raw)
tanpa = urlunsplit((u.scheme, u.hostname + ((":" + str(u.port)) if u.port else ""), u.path, u.query, u.fragment))
with open(sys.argv[1], "w") as f:
    f.write(f"export HTTPS_PROXY={tanpa}\nexport https_proxy={tanpa}\n")
    f.write("export SSL_CERT_FILE=/run/hatch/egress-tls/ca-bundle.pem\n")
    f.write("export NODE_EXTRA_CA_CERTS=/run/hatch/egress-tls/ca-bundle.pem\n")
PY
  log "egress-proxy.env diperbarui (userinfo dibuang)"
else
  log "PERINGATAN: env HTTPS_PROXY pemanggil kosong — egress-proxy.env lama dipertahankan"
fi
[ -f "$DEPLOY/egress-proxy.env" ] && . "$DEPLOY/egress-proxy.env"

# --- 2. Tata letak runtime: binary membaca .env + storage/ dari cwd.
ln -sfn "$DATA/.env" "$DEPLOY/.env"
ln -sfn "$DATA/storage" "$DEPLOY/storage"

# --- 3. Komponen tunnel bersama (DANWA): nyalakan hanya bila port mati.
port_terbuka() { (exec 3<>"/dev/tcp/$1/$2") 2>/dev/null && exec 3>&- 3<&-; }
mulai_bila_mati() { # nama host port cmd...
  local nama="$1" host="$2" port="$3"; shift 3
  if port_terbuka "$host" "$port"; then
    log "$nama sudah mendengar di $host:$port (berbagi dengan DANWA) — dilewati"
  else
    log "$nama belum jalan — menyalakan di bawah loop penjaga ULTIWA"
    ULTIWA_RUN_DIR="$RUN" nohup bash "$DEPLOY/tunnel-loop.sh" "$nama" "$LOGS/$nama.log" "$@" >>"$LOGS/$nama.log" 2>&1 &
  fi
}
mulai_bila_mati mini-dns 127.0.0.2 53 python3 "$DANWA/mini-dns.py"
mulai_bila_mati edge-forwarder 127.0.0.1 7844 python3 "$DANWA/edge-forwarder.py"

# --- 4. cloudflared ULTIWA: hanya bila token tunnel sudah diberikan pemilik.
# WAJIB jalan di dalam chroot DANWA (pelajaran DANWA): DNS host/sandbox
# SERVFAIL untuk query SRV argotunnel, jadi cloudflared di host PASTI mati
# di edge discovery ("server misbehaving"). Di dalam chroot, resolv.conf
# menunjuk mini-dns 127.0.0.2 (TCP) yang menjawab SRV/A argotunnel secara
# lokal, dan edge-forwarder 127.0.0.1:7844 memproksi koneksi keluarnya.
if [ -s "$DATA/cloudflared-token.txt" ]; then
  ROOT="$DANWA/rootfs"
  cp -f "$DANWA/cloudflared" "$ROOT/usr/local/bin/cloudflared"
  cp -f "$DATA/cloudflared-token.txt" "$ROOT/etc/cloudflared-token-ultiwa" && chmod 600 "$ROOT/etc/cloudflared-token-ultiwa"
  if port_terbuka 127.0.0.1 20242; then
    log "cloudflared ULTIWA sudah jalan — dilewati"
  else
    ULTIWA_RUN_DIR="$RUN" nohup bash "$DEPLOY/tunnel-loop.sh" cloudflared "$LOGS/cloudflared.log" \
      chroot "$ROOT" /bin/bash -c 'exec /usr/local/bin/cloudflared tunnel --no-autoupdate --protocol http2 --metrics 127.0.0.1:20242 run --token "$(cat /etc/cloudflared-token-ultiwa)"' \
      >>"$LOGS/cloudflared.log" 2>&1 &
    log "cloudflared ULTIWA dinyalakan (di dalam chroot DANWA, metrik 20242)"
  fi
  # Watchdog tunnel: menjaga kasus "proses hidup tapi tunnel putus"
  # (ha_connections=0). Skripnya sendiri ber-flock, jadi aman dipanggil
  # berulang — instance kedua langsung keluar.
  nohup bash "$DEPLOY/tunnel-watchdog.sh" >>"$LOGS/tunnel-watchdog.log" 2>&1 &
else
  log "PERINGATAN: data/cloudflared-token.txt belum ada — tunnel publik dilewati (subdomain menunggu pemilik)"
fi

# --- 5. Layanan aplikasi di bawah service-loop.sh.
export ULTIWA_RUN_DIR="$RUN"
start_loop() { # nama log cmd...
  local nama="$1" logf="$2"; shift 2
  nohup bash "$DEPLOY/service-loop.sh" "$nama" "$logf" "$DEPLOY" "$@" >>"$logf" 2>&1 &
}
start_loop web "$LOGS/web.log" env SERVER_HOST=127.0.0.1 SERVER_PORT=9010 "$DEPLOY/bin/ultiwa"
if "$DEPLOY/bin/ultiwa" --help 2>/dev/null | grep -q "queue:work"; then
  start_loop worker "$LOGS/worker.log" "$DEPLOY/bin/ultiwa" queue:work
else
  log "binary tidak menyediakan queue:work — worker dilewati"
fi
if "$DEPLOY/bin/ultiwa" --help 2>/dev/null | grep -q "schedule:work"; then
  start_loop scheduler "$LOGS/scheduler.log" "$DEPLOY/bin/ultiwa" schedule:work
else
  log "binary tidak menyediakan schedule:work — scheduler dilewati"
fi

# --- 6. Tunggu web sehat.
for _ in $(seq 1 30); do
  if curl -s -o /dev/null -w '%{http_code}' --max-time 2 http://127.0.0.1:9010/up 2>/dev/null | grep -q 200; then
    log "web SEHAT: http://127.0.0.1:9010/up -> 200"
    exit 0
  fi
  sleep 1
done
log "GAGAL: web tidak sehat dalam 30 detik — lihat $LOGS/web.log"
exit 1
