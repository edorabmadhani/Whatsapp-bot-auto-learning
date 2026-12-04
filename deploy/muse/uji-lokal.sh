#!/usr/bin/env bash
# uji-lokal.sh — uji ketahanan tumpukan ULTIWA di VM MUSE.
# Adaptasi VM: skenario Docker di plan diganti padanan native —
# (a) start -> status + /up 200; (b) start kedua -> jumlah proses tetap;
# (c) bunuh proses web -> /up pulih <=10 dtk (loop penjaga);
# (d) matikan semua + pidfile dibersihkan + start TANPA env proxy ->
#     tumpukan naik dan egress-proxy.env lama utuh;
# (e) log TIDAK ditimpa (baris sebelum restart masih ada).
set -u
DEPLOY="${ULTIWA_DEPLOY:-/home/hatch/workspace/ultiwa-deploy}"
GAGAL=0
cek() { # nama kondisi(0/1)
  if [ "$2" = "0" ]; then echo "LOLOS: $1"; else echo "GAGAL: $1"; GAGAL=1; fi
}
up200() { curl -s -o /dev/null -w '%{http_code}' --max-time 3 http://127.0.0.1:9010/up 2>/dev/null | grep -q 200; }
jumlah_web() { bash "$DEPLOY/ultiwa-ctl.sh" status web | grep -c "web: loop"; }

# (a)
bash "$DEPLOY/start-ultiwa.sh" >/dev/null 2>&1
up200; cek "(a) start -> /up 200" $?

# (b)
bash "$DEPLOY/start-ultiwa.sh" >/dev/null 2>&1
[ "$(jumlah_web)" = "1" ]; cek "(b) start kedua -> tetap 1 loop web" $?

# (c)
CHILD="$(cat "$DEPLOY/run/web.child.pid" 2>/dev/null)"
[ -n "$CHILD" ] && kill "$CHILD" 2>/dev/null
pulih=1
for _ in $(seq 1 10); do sleep 1; if up200; then pulih=0; break; fi; done
cek "(c) web dibunuh -> pulih <=10 dtk" $pulih

# (e) siapkan penanda log sebelum restart penuh
PENANDA="PENANDA-UJI-$(date +%s)"
echo "$PENANDA" >> "$DEPLOY/logs/web.log"

# (d)
bash "$DEPLOY/ultiwa-ctl.sh" stop >/dev/null 2>&1
rm -f "$DEPLOY"/run/*.pid "$DEPLOY"/run/*.child.pid
EGRESS_SEBELUM="$(md5sum "$DEPLOY/egress-proxy.env" 2>/dev/null | cut -d' ' -f1)"
env -u HTTPS_PROXY -u https_proxy -u HTTP_PROXY -u http_proxy bash "$DEPLOY/start-ultiwa.sh" >/dev/null 2>&1
up200; cek "(d) start tanpa env proxy -> /up 200" $?
EGRESS_SESUDAH="$(md5sum "$DEPLOY/egress-proxy.env" 2>/dev/null | cut -d' ' -f1)"
[ "$EGRESS_SEBELUM" = "$EGRESS_SESUDAH" ]; cek "(d2) egress-proxy.env lama utuh" $?

# (e)
grep -q "$PENANDA" "$DEPLOY/logs/web.log"; cek "(e) log append-only (penanda lama masih ada)" $?

echo "---"
[ "$GAGAL" = "0" ] && echo "UJI LOKAL: SEMUA LOLOS" || echo "UJI LOKAL: ADA GAGAL"
exit "$GAGAL"
