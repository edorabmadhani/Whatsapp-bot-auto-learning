#!/usr/bin/env bash
# service-loop.sh <nama> <logfile> <workdir> <cmd...> — diadaptasi dari DANWA (service-loop.sh PR #6), RUNDIR diganti ke run/ deploy ULTIWA
# Loop penjaga generik untuk layanan aplikasi DANWA di dalam chroot
# (gateway, queue, proxy, panel). Menggantikan guard `pgrep -f` di
# entrypoint, yang salah membaca "sudah berjalan" saat teks perintahnya
# muncul di proses lain (insiden 2026-12-03: proxy :8080 dilewati padahal
# mati -> Error 1033, dan hook tidak bisa memulihkan).
#
# Identitas layanan = kunci flock run/ ULTIWA <nama>.lock, bukan teks proses:
# - Hanya satu loop per layanan: loop kedua gagal mengambil kunci lalu keluar.
# - Kunci lepas sendiri saat loop mati atau VM diganti; tidak ada kunci basi.
# - Pidfile untuk danwa-ctl.sh: <nama>.pid (loop), <nama>.child.pid (proses),
#   <nama>.cmd (argv proses, dipakai danwa-ctl untuk memastikan PID-nya benar).
# SIGTERM ke loop -> anak ikut dihentikan, loop keluar, kunci lepas.
NAME="$1"; LOG="$2"; WORKDIR="$3"; shift 3
RUNDIR="${ULTIWA_RUN_DIR:-/home/hatch/workspace/ultiwa-deploy/run}"
mkdir -p "$RUNDIR"
exec 9>"$RUNDIR/$NAME.lock"
flock -n 9 || exit 0

# Anak yatim dari loop sebelumnya (loop mati paksa, anaknya masih hidup)
# akan memegang port dan membuat proses baru gagal terus. Hentikan dulu,
# hanya bila argv-nya sama persis dengan perintah layanan ini.
old="$(cat "$RUNDIR/$NAME.child.pid" 2>/dev/null)"
if [ -n "$old" ] && [ -r "/proc/$old/cmdline" ] && \
   [ "$(od -An -tx1 "/proc/$old/cmdline")" = "$(printf '%s\0' "$@" | od -An -tx1)" ]; then
  echo "[$(date -Is)] [loop $NAME] hentikan proses yatim $old dari loop sebelumnya" >> "$LOG"
  kill "$old" 2>/dev/null
  for _ in $(seq 1 20); do [ -d "/proc/$old" ] || break; sleep 0.5; done
  [ -d "/proc/$old" ] && kill -9 "$old" 2>/dev/null
fi

echo "$$" > "$RUNDIR/$NAME.pid"
printf '%s\0' "$@" > "$RUNDIR/$NAME.cmd"
child=""
stop() {
  [ -n "$child" ] && kill "$child" 2>/dev/null
  echo "[$(date -Is)] [loop $NAME] dihentikan (SIGTERM)" >> "$LOG"
  rm -f "$RUNDIR/$NAME.pid" "$RUNDIR/$NAME.child.pid"
  exit 0
}
trap stop TERM INT

cd "$WORKDIR" || { echo "[$(date -Is)] [loop $NAME] workdir $WORKDIR tidak ada" >> "$LOG"; exit 1; }
while true; do
  echo "[$(date -Is)] [loop $NAME] mulai: $*" >> "$LOG"
  # 9>&- : proses anak tidak mewarisi kunci. Kalau loop mati tapi anaknya
  # yatim, start-danwa.sh tetap bisa menyalakan loop baru.
  "$@" >> "$LOG" 2>&1 9>&- &
  child=$!
  echo "$child" > "$RUNDIR/$NAME.child.pid"
  wait "$child"
  rc=$?
  child=""
  rm -f "$RUNDIR/$NAME.child.pid"
  echo "[$(date -Is)] [loop $NAME] proses berhenti (kode $rc) — restart 5 detik" >> "$LOG"
  # sleep di latar + wait: SIGTERM langsung ditangani, tidak menunggu sleep selesai.
  sleep 5 9>&- &
  wait $!
done
