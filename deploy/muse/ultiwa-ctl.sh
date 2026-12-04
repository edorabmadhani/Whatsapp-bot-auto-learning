#!/usr/bin/env bash
# ultiwa-ctl.sh status|stop|restart [layanan...]
# Kendali layanan aplikasi ULTIWA (host-side) lewat pidfile service-loop.sh.
# Layanan: web worker scheduler gateway (default: semuanya).
#
# Pakai ini, JANGAN membunuh proses berdasar pola teks perintah: pola itu juga cocok dengan shell
# agen yang memuat teks itu, dan sudah tiga kali membunuh shell pemanggilnya.
# Script ini hanya mengirim sinyal ke PID yang argv-nya (/proc/<pid>/cmdline)
# sama persis dengan yang dicatat loop.
# Komponen tunnel TIDAK dikendalikan dari sini.
DEPLOY=/home/hatch/workspace/ultiwa-deploy
RUNDIR="$DEPLOY/run"
ALL="web worker scheduler gateway"

usage() { echo "pakai: $0 status|stop|restart [${ALL// /|}]..." >&2; exit 2; }
ACTION="${1:-}"; shift || true
case "$ACTION" in status|stop|restart) ;; *) usage ;; esac
NAMES="${*:-$ALL}"
for n in $NAMES; do case " $ALL " in *" $n "*) ;; *) usage ;; esac; done

# PID loop sah bila argv-nya diawali "bash /service-loop.sh <nama> ".
loop_pid() {
  local n="$1" pid
  pid="$(cat "$RUNDIR/$n.pid" 2>/dev/null)" || return 1
  [ -n "$pid" ] && [ -r "/proc/$pid/cmdline" ] || return 1
  local want; want="$(printf 'bash\0%s/service-loop.sh\0%s\0' "$DEPLOY" "$n" | od -An -tx1 | tr -d ' \n')"
  local got; got="$(head -c "$(( ${#want} / 2 ))" "/proc/$pid/cmdline" | od -An -tx1 | tr -d ' \n')"
  [ "$want" = "$got" ] && echo "$pid"
}

# PID anak sah bila argv-nya sama persis dengan <nama>.cmd.
child_pid() {
  local n="$1" pid
  pid="$(cat "$RUNDIR/$n.child.pid" 2>/dev/null)" || return 1
  [ -n "$pid" ] && [ -r "/proc/$pid/cmdline" ] || return 1
  # Bandingkan isi lewat od, bukan cmp: ukuran berkas /proc selalu 0, dan
  # cmp menganggap berkas beda ukuran pasti berbeda.
  [ "$(od -An -tx1 "/proc/$pid/cmdline")" = "$(od -An -tx1 "$RUNDIR/$n.cmd")" ] && echo "$pid"
}

status() {
  local n lp cp
  for n in $NAMES; do
    lp="$(loop_pid "$n")"; cp="$(child_pid "$n")"
    if [ -n "$lp" ]; then
      echo "$n: loop $lp, proses ${cp:-(sedang restart)}"
    else
      echo "$n: MATI${cp:+ (proses yatim $cp tanpa loop)}"
    fi
  done
}

stop() {
  local n lp cp i
  for n in $NAMES; do
    lp="$(loop_pid "$n")"; cp="$(child_pid "$n")"
    if [ -z "$lp" ] && [ -z "$cp" ]; then echo "$n: sudah mati"; continue; fi
    [ -n "$lp" ] && kill "$lp"
    # Loop menghentikan anaknya sendiri. Proses yatim (tanpa loop) dihentikan di sini.
    [ -z "$lp" ] && [ -n "$cp" ] && kill "$cp"
    for i in $(seq 1 20); do
      { [ -n "$lp" ] && [ -d "/proc/$lp" ]; } || { [ -n "$cp" ] && [ -d "/proc/$cp" ]; } || break
      sleep 0.5
    done
    if { [ -n "$cp" ] && [ -d "/proc/$cp" ]; }; then
      kill -9 "$cp" 2>/dev/null; echo "$n: proses $cp dipaksa berhenti (SIGKILL)"
    fi
    echo "$n: dihentikan"
  done
}

case "$ACTION" in
  status) status ;;
  stop) stop ;;
  restart) stop; bash "$DEPLOY/start-ultiwa.sh"; sleep 3; status ;;
esac
