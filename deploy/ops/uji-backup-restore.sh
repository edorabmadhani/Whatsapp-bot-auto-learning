#!/usr/bin/env bash
# uji-backup-restore.sh — uji otomatis backup+restore+monitor+watchdog di
# SALINAN DATA UJI (dibuat sementara di /tmp; TIDAK menyentuh data live).
# Keluar 0 bila semua lulus.   bash deploy/ops/uji-backup-restore.sh
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
W="$(mktemp -d /tmp/ultiwa-uji-ops.XXXXXX)"
trap 'rm -rf "$W"' EXIT
LULUS=0; GAGAL=0
cek() { # cek <nama> <perintah...>
  local nama="$1"; shift
  if "$@" >/dev/null 2>&1; then echo "  ok   $nama"; LULUS=$((LULUS+1)); else echo "  GAGAL $nama"; GAGAL=$((GAGAL+1)); fi
}
kode() { "$@" >/dev/null 2>&1; echo $?; }

# --- data uji: SQLite WAL + dokumen + kredensial palsu -----------------
D="$W/data"
mkdir -p "$D/storage/app/pengetahuan/1" "$D/wa-credentials/nomor-uji" "$D/wa-status"
DB="$D/storage/app/ultiwa.sqlite"
sq() { python3 "$HERE/sqlq.py" "$@"; }
sq exec "$DB" <<'SQL'
PRAGMA journal_mode=WAL;
CREATE TABLE usaha (id INTEGER PRIMARY KEY, nama TEXT);
CREATE TABLE pesan (id INTEGER PRIMARY KEY AUTOINCREMENT, usaha_id INTEGER, isi TEXT);
CREATE TABLE jobs (id INTEGER PRIMARY KEY);
CREATE TABLE log_error (id INTEGER PRIMARY KEY, level TEXT, dibuat_pada TEXT);
INSERT INTO usaha(nama) VALUES ('Uji A'),('Uji B');
SQL
for i in $(seq 1 500); do echo "INSERT INTO pesan(usaha_id,isi) VALUES ($((i%2+1)),'pesan uji $i');"; done | sq exec "$DB"
head -c 4096 /dev/urandom > "$D/storage/app/pengetahuan/1/dok.pdf"
echo "kredensial-palsu-uji" > "$D/wa-credentials/nomor-uji/creds.json"
echo '{"nomor":"uji","status":"connected"}' > "$D/wa-status/uji.json"
echo "APP_KEY=base64:dummy-uji" > "$D/.env"

# Penulis latar: terus menulis selama backup (uji konsistensi WAL).
python3 - "$DB" <<'PY' &
import sqlite3, sys
db = sqlite3.connect(sys.argv[1], timeout=5, isolation_level=None)
for i in range(300):
    db.execute("INSERT INTO pesan(usaha_id,isi) VALUES (1,?)", (f"live {i}",))
PY
PENULIS=$!

echo "== backup"
OUT="$W/cadangan"
bash "$HERE/backup-ultiwa.sh" --data "$D" --out "$OUT" --keep 2
wait "$PENULIS" 2>/dev/null
ARSIP="$(ls -1 "$OUT"/ultiwa-backup-*.tar.gz | head -n1)"
cek "arsip ada + checksum" test -f "$ARSIP" -a -f "$ARSIP.sha256"
cek "arsip mode 600" test "$(stat -c %a "$ARSIP")" = "600"
cek "folder cadangan mode 700" test "$(stat -c %a "$OUT")" = "700"
cek "arsip memuat sqlite+dok+wa+env" bash -c "tar -tzf '$ARSIP' | grep -q ultiwa.sqlite && tar -tzf '$ARSIP' | grep -q pengetahuan/1/dok.pdf && tar -tzf '$ARSIP' | grep -q wa-credentials/nomor-uji/creds.json && tar -tzf '$ARSIP' | grep -q '/env$'"

echo "== restore ke target kosong"
R="$W/pulih"
cek "restore sukses" bash "$HERE/restore-ultiwa.sh" "$ARSIP" --to "$R" --dengan-env
cek "integrity_check ok" test "$(sq check "$R/storage/app/ultiwa.sqlite")" = "ok"
cek "usaha = 2" test "$(sq scalar "$R/storage/app/ultiwa.sqlite" 'select count(*) from usaha')" = "2"
N="$(sq scalar "$R/storage/app/ultiwa.sqlite" 'select count(*) from pesan')"
cek "pesan >= 500 (snapshot konsisten saat penulis jalan)" test "$N" -ge 500
cek "dokumen identik" cmp "$D/storage/app/pengetahuan/1/dok.pdf" "$R/storage/app/pengetahuan/1/dok.pdf"
cek "kredensial wa identik" cmp "$D/wa-credentials/nomor-uji/creds.json" "$R/wa-credentials/nomor-uji/creds.json"
cek ".env dipulihkan 600" test "$(stat -c %a "$R/.env")" = "600"

echo "== pengaman restore"
cek "tolak menimpa tanpa --force (exit 5)" test "$(kode bash "$HERE/restore-ultiwa.sh" "$ARSIP" --to "$R")" = "5"
cek "--force memindahkan data lama, tidak menghapus" bash -c "bash '$HERE/restore-ultiwa.sh' '$ARSIP' --to '$R' --force && ls -d '$R'/.sebelum-restore-*/storage/app/ultiwa.sqlite"
cek "tolak target live tanpa --konfirmasi-live (exit 5)" test "$(ULTIWA_LIVE_DATA_DIR="$R" kode bash "$HERE/restore-ultiwa.sh" "$ARSIP" --to "$R" --force)" = "5"
cp "$ARSIP" "$W/rusak.tar.gz"; cp "$ARSIP.sha256" "$W/rusak.tar.gz.sha256"
sed -i 's/ultiwa-backup-[0-9-]*\.tar\.gz/rusak.tar.gz/' "$W/rusak.tar.gz.sha256"
printf 'X' | dd of="$W/rusak.tar.gz" bs=1 seek=100 conv=notrunc 2>/dev/null
cek "arsip rusak ditolak (exit 4)" test "$(kode bash "$HERE/restore-ultiwa.sh" "$W/rusak.tar.gz" --to "$W/pulih2")" = "4"

echo "== rotasi & tanpa env"
sleep 1; bash "$HERE/backup-ultiwa.sh" --data "$D" --out "$OUT" --keep 2 --tanpa-env >/dev/null
sleep 1; bash "$HERE/backup-ultiwa.sh" --data "$D" --out "$OUT" --keep 2 --tanpa-env >/dev/null
cek "rotasi menyisakan 2 arsip" test "$(ls -1 "$OUT"/ultiwa-backup-*.tar.gz | wc -l)" = "2"
TERBARU="$(ls -1 "$OUT"/ultiwa-backup-*.tar.gz | tail -n1)"
cek "--tanpa-env tidak memuat env" bash -c "! tar -tzf '$TERBARU' | grep -q '/env$'"
cek "tanpa --data ditolak (exit 2)" test "$(kode bash "$HERE/backup-ultiwa.sh" --out "$OUT")" = "2"

echo "== monitor"
export ULTIWA_DATA_DIR="$D" ULTIWA_BACKUP_DIR="$OUT" ULTIWA_LOCAL_URL=http://127.0.0.1:9 ULTIWA_GATEWAY_URL=http://127.0.0.1:9
cek "monitor melaporkan app mati (exit 1)" test "$(ULTIWA_STATE_DIR="$W/state" kode bash "$HERE/monitor-ultiwa.sh")" = "1"
cek "alert tercatat di alert.log" test -s "$W/state/alert.log"
cek "alert tidak diulang saat status sama" bash -c "n1=\$(wc -l < '$W/state/alert.log'); ULTIWA_STATE_DIR='$W/state' bash '$HERE/monitor-ultiwa.sh' >/dev/null; [ \$(wc -l < '$W/state/alert.log') = \$n1 ]"
# Antrean menumpuk + backup basi terdeteksi.
for i in $(seq 1 600); do echo "INSERT INTO jobs(id) VALUES ($i);"; done | sq exec "$DB"
cek "antrean menumpuk terdeteksi" bash -c "ULTIWA_STATE_DIR='$W/state3' bash '$HERE/monitor-ultiwa.sh' | grep -q 'antrean jobs'"
cek "backup basi terdeteksi" bash -c "ULTIWA_BACKUP_MAKS_JAM=0 ULTIWA_STATE_DIR='$W/state4' bash '$HERE/monitor-ultiwa.sh' | grep -q 'backup terakhir' || (touch -d '3 days ago' '$OUT'/ultiwa-backup-*.tar.gz; ULTIWA_STATE_DIR='$W/state5' bash '$HERE/monitor-ultiwa.sh' | grep -q 'backup terakhir')"
# Web+gateway sehat (server palsu) -> kembali SEHAT dan alert PULIH.
mkdir -p "$W/www"; echo ok > "$W/www/up"; mkdir -p "$W/www2"; echo ok > "$W/www2/sehat"
python3 -m http.server 18991 --bind 127.0.0.1 --directory "$W/www" >/dev/null 2>&1 & S1=$!
python3 -m http.server 18992 --bind 127.0.0.1 --directory "$W/www2" >/dev/null 2>&1 & S2=$!
sleep 1
echo "DELETE FROM jobs;" | sq exec "$DB"; touch "$OUT"/ultiwa-backup-*.tar.gz
cek "semua sehat -> SEHAT, exit 0" bash -c "ULTIWA_LOCAL_URL=http://127.0.0.1:18991 ULTIWA_GATEWAY_URL=http://127.0.0.1:18992 ULTIWA_STATE_DIR='$W/state' bash '$HERE/monitor-ultiwa.sh' | grep -q '^SEHAT'"
cek "pemulihan tercatat (PULIH)" grep -q "ULTIWA PULIH" "$W/state/alert.log"
kill "$S1" "$S2" 2>/dev/null; wait "$S1" "$S2" 2>/dev/null

echo "== watchdog (runtime palsu)"
FAKE="$W/fakert"; mkdir -p "$W/rt"
cat > "$FAKE" <<'SH'
#!/usr/bin/env bash
# runtime palsu: inspect membaca status dari $RT_DIR/<nama>.state (running|stopped|absen)
d="$RT_DIR"
case "$1" in
  inspect)
    if [ "$2" = "-f" ]; then n="$4"; else n="$2"; fi
    s="$(cat "$d/$n.state" 2>/dev/null || echo absen)"
    [ "$s" = "absen" ] && exit 1
    if [ "$2" = "-f" ]; then [ "$s" = "running" ] && echo true || echo false; fi
    exit 0 ;;
  start|restart) echo "$1 $2" >> "$d/aksi.log"; echo running > "$d/$2.state"; exit 0 ;;
esac
SH
chmod +x "$FAKE"
export RT_DIR="$W/rt" ULTIWA_RUNTIME="$FAKE" ULTIWA_TUNNEL_METRICS=http://127.0.0.1:9/metrics
echo stopped > "$W/rt/ultiwa.state"; echo running > "$W/rt/cloudflared-ultiwa.state"
cek "container mati -> start" bash -c "ULTIWA_STATE_DIR='$W/w1' bash '$HERE/watchdog-container.sh' && grep -q '^start ultiwa' '$W/rt/aksi.log'"
cek "container sehat tidak disentuh" bash -c "rm -f '$W/rt/aksi.log'; echo running > '$W/rt/ultiwa.state'; ULTIWA_LOCAL_URL=http://127.0.0.1:18991 ULTIWA_STATE_DIR='$W/w2' ULTIWA_TUNNEL_CONTAINER= bash '$HERE/watchdog-container.sh'; [ ! -f '$W/rt/aksi.log' ]"
# /up gagal dua kali berturut -> restart app (cek pertama saja belum).
rm -f "$W/rt/aksi.log"
ULTIWA_LOCAL_URL=http://127.0.0.1:9 ULTIWA_STATE_DIR="$W/w3" ULTIWA_TUNNEL_CONTAINER= bash "$HERE/watchdog-container.sh" >/dev/null
cek "gagal /up sekali belum restart" test ! -f "$W/rt/aksi.log"
ULTIWA_LOCAL_URL=http://127.0.0.1:9 ULTIWA_STATE_DIR="$W/w3" ULTIWA_TUNNEL_CONTAINER= bash "$HERE/watchdog-container.sh" >/dev/null
cek "gagal /up dua kali -> restart app" grep -q '^restart ultiwa' "$W/rt/aksi.log"
# Tunnel: ha_connections tak terbaca dua kali -> restart tunnel saja.
rm -f "$W/rt/aksi.log"; echo running > "$W/rt/ultiwa.state"
for _ in 1 2; do ULTIWA_LOCAL_URL=http://127.0.0.1:9 ULTIWA_APP_CONTAINER=tidak-ada ULTIWA_STATE_DIR="$W/w4" bash "$HERE/watchdog-container.sh" >/dev/null; done
cek "tunnel bermasalah dua kali -> restart tunnel" grep -q '^restart cloudflared-ultiwa' "$W/rt/aksi.log"
# Batas 3 restart/jam.
rm -f "$W/rt/aksi.log"
for _ in 1 2 3 4 5 6 7 8; do echo stopped > "$W/rt/ultiwa.state"; ULTIWA_STATE_DIR="$W/w5" ULTIWA_TUNNEL_CONTAINER= bash "$HERE/watchdog-container.sh" >/dev/null; done
cek "maks 3 restart per jam" test "$(grep -c '^start ultiwa' "$W/rt/aksi.log")" = "3"

echo
echo "HASIL: lulus=$LULUS gagal=$GAGAL"
[ "$GAGAL" = "0" ]
