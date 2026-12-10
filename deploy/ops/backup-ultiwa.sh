#!/usr/bin/env bash
# backup-ultiwa.sh — cadangan konsisten data ULTIWA (Fase 5).
#
#   backup-ultiwa.sh --data <DATA_DIR> --out <BACKUP_DIR> [--keep 14] [--tanpa-env]
#
# Isi arsip (tar.gz, mode 600, di dalam satu folder ultiwa-backup-<waktu>/):
#   ultiwa.sqlite    snapshot konsisten (sqlite3 .backup, aman saat web jalan/WAL)
#   pengetahuan/     dokumen unggahan tenant      (DATA/storage/app/pengetahuan)
#   wa-credentials/  kredensial sesi WhatsApp     (DATA/wa-credentials)
#   wa-status/       status nomor gateway         (DATA/wa-status)
#   env              salinan DATA/.env            (kecuali --tanpa-env)
#   MANIFEST.sha256  checksum tiap berkas di atas
#
# Aman: sumber hanya DIBACA (tidak pernah diubah/dihapus), isi rahasia tidak
# dicetak, arsip dibuat 600. --data dan --out WAJIB eksplisit (tidak ada
# default ke data live agar tidak terpicu tak sengaja). Env opsional:
# ULTIWA_PENGETAHUAN_DIR bila folder dokumen tidak di DATA/storage/app/pengetahuan.
set -euo pipefail
umask 077

DATA=""; OUT=""; KEEP=14; DENGAN_ENV=1
while [ $# -gt 0 ]; do
  case "$1" in
    --data) DATA="${2:-}"; shift 2 ;;
    --out) OUT="${2:-}"; shift 2 ;;
    --keep) KEEP="${2:-}"; shift 2 ;;
    --tanpa-env) DENGAN_ENV=0; shift ;;
    *) echo "argumen tidak dikenal: $1" >&2; exit 2 ;;
  esac
done
[ -n "$DATA" ] && [ -n "$OUT" ] || { echo "pakai: $0 --data DIR --out DIR [--keep N] [--tanpa-env]" >&2; exit 2; }
case "$KEEP" in ''|*[!0-9]*) echo "--keep harus angka" >&2; exit 2 ;; esac
[ "$KEEP" -ge 1 ] || { echo "--keep minimal 1" >&2; exit 2; }
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
command -v python3 >/dev/null || { echo "python3 tidak ada" >&2; exit 3; }
sq() { python3 "$HERE/sqlq.py" "$@"; }

DB="$DATA/storage/app/ultiwa.sqlite"
DOK="${ULTIWA_PENGETAHUAN_DIR:-$DATA/storage/app/pengetahuan}"
[ -f "$DB" ] || { echo "GAGAL: $DB tidak ada" >&2; exit 3; }
mkdir -p "$OUT"; chmod 700 "$OUT"

WAKTU="$(date +%Y%m%d-%H%M%S)"
NAMA="ultiwa-backup-$WAKTU"
TMP="$(mktemp -d "$OUT/.tmp-$WAKTU.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
STAGE="$TMP/$NAMA"
mkdir -p "$STAGE"

# 1. Snapshot SQLite konsisten (tunggu kunci tulis hingga 20 dtk).
sq backup "$DB" "$STAGE/ultiwa.sqlite"
HASIL="$(sq check "$STAGE/ultiwa.sqlite")"
[ "$HASIL" = "ok" ] || { echo "GAGAL: integrity_check snapshot = $HASIL" >&2; exit 4; }

# 2. Berkas pendamping (disalin apa adanya; tidak dibaca/dicetak).
[ -d "$DOK" ] && cp -a "$DOK" "$STAGE/pengetahuan"
[ -d "$DATA/wa-credentials" ] && cp -a "$DATA/wa-credentials" "$STAGE/wa-credentials"
[ -d "$DATA/wa-status" ] && cp -a "$DATA/wa-status" "$STAGE/wa-status"
if [ "$DENGAN_ENV" = "1" ] && [ -f "$DATA/.env" ]; then cp -a "$DATA/.env" "$STAGE/env"; fi

# 3. Manifest checksum + info.
( cd "$STAGE" && find . -type f ! -name MANIFEST.sha256 -print0 | sort -z | xargs -0 -r sha256sum > MANIFEST.sha256 )
{
  echo "dibuat=$WAKTU"
  echo "host=$(hostname)"
  echo "berkas=$(wc -l < "$STAGE/MANIFEST.sha256")"
  echo "tabel=$(sq scalar "$STAGE/ultiwa.sqlite" "select count(*) from sqlite_master where type='table'")"
  echo "usaha=$(sq scalar "$STAGE/ultiwa.sqlite" 'select count(*) from usaha' || echo '?')"
} > "$STAGE/INFO.txt"

# 4. Arsip 600 + checksum arsip, lalu pindah atomik ke OUT.
ARSIP="$OUT/$NAMA.tar.gz"
tar -czf "$TMP/$NAMA.tar.gz" -C "$TMP" "$NAMA"
chmod 600 "$TMP/$NAMA.tar.gz"
( cd "$TMP" && sha256sum "$NAMA.tar.gz" > "$NAMA.tar.gz.sha256" )
mv "$TMP/$NAMA.tar.gz" "$ARSIP"
mv "$TMP/$NAMA.tar.gz.sha256" "$ARSIP.sha256"
chmod 600 "$ARSIP" "$ARSIP.sha256"

# 5. Rotasi: simpan KEEP arsip terbaru (nama berurut waktu).
ls -1 "$OUT"/ultiwa-backup-*.tar.gz 2>/dev/null | sort | head -n "-$KEEP" | while read -r lama; do
  rm -f -- "$lama" "$lama.sha256"
done

echo "OK $ARSIP ($(du -h "$ARSIP" | cut -f1))"
