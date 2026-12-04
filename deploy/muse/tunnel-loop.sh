#!/usr/bin/env bash
# tunnel-loop.sh <nama> <logfile> <cmd...>
# Loop penjaga generik untuk komponen tunnel DANWA (mini-dns,
# edge-forwarder, cloudflared): jalankan cmd, catat berhenti-nya
# bertimestamp ke logfile yang sama, restart setelah 5 detik.
# Log TIDAK pernah ditimpa — selalu append, supaya bukti forensik
# antar-restart tidak hilang (pelajaran insiden 530, 2026-12-02).
NAME="$1"; LOG="$2"; shift 2
# Satu loop per nama: instance kedua langsung keluar (start-ultiwa.sh bisa
# dipanggil berulang dan metrik cloudflared sempat tertutup saat crash,
# yang dulu melahirkan loop ganda).
RUNDIR="${ULTIWA_RUN_DIR:-/home/hatch/workspace/ultiwa-deploy/run}"
mkdir -p "$RUNDIR"
exec 9>"$RUNDIR/tunnel-$NAME.lock"
flock -n 9 || { echo "[$(date -Is)] [loop $NAME] instance lain sudah jalan — keluar" >> "$LOG"; exit 0; }
MAXLOG=5242880  # 5 MB — log sekarang append, jadi wajib ada rotasi
while true; do
  if [ -f "$LOG" ] && [ "$(stat -c%s "$LOG" 2>/dev/null || echo 0)" -gt "$MAXLOG" ]; then
    mv "$LOG" "$LOG.1"
    echo "[$(date -Is)] [loop $NAME] log dirotasi (>5 MB) ke $LOG.1" >> "$LOG"
  fi
  echo "[$(date -Is)] [loop $NAME] mulai: $*" >> "$LOG"
  "$@" >> "$LOG" 2>&1
  rc=$?
  echo "[$(date -Is)] [loop $NAME] proses berhenti (kode $rc) — restart 5 detik" >> "$LOG"
  sleep 5
done
