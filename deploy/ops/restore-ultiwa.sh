#!/usr/bin/env bash
# restore-ultiwa.sh — pulihkan arsip backup-ultiwa.sh ke folder DATA (Fase 5).
#
#   restore-ultiwa.sh <arsip.tar.gz> --to <DATA_DIR> [--dengan-env] [--force] [--konfirmasi-live]
#
# Pengaman:
#   * Memverifikasi checksum arsip (.sha256), MANIFEST isi, dan PRAGMA integrity_check.
#   * Menolak bila DATA_DIR sudah berisi ultiwa.sqlite, kecuali --force; dengan
#     --force data lama DIPINDAH ke DATA_DIR/.sebelum-restore-<waktu>/ (tidak dihapus).
#   * Bila ULTIWA_LIVE_DATA_DIR sama dengan --to, wajib --konfirmasi-live dan layanan
#     web/worker/scheduler/gateway harus sudah dihentikan (ultiwa-ctl.sh stop).
#   * .env hanya dipulihkan dengan --dengan-env (isinya tidak dicetak).
set -euo pipefail
umask 077

ARSIP="${1:-}"; shift || true
TO=""; ENV=0; FORCE=0; LIVE_OK=0
while [ $# -gt 0 ]; do
  case "$1" in
    --to) TO="${2:-}"; shift 2 ;;
    --dengan-env) ENV=1; shift ;;
    --force) FORCE=1; shift ;;
    --konfirmasi-live) LIVE_OK=1; shift ;;
    *) echo "argumen tidak dikenal: $1" >&2; exit 2 ;;
  esac
done
[ -f "$ARSIP" ] && [ -n "$TO" ] || { echo "pakai: $0 ARSIP.tar.gz --to DATA_DIR [--dengan-env] [--force] [--konfirmasi-live]" >&2; exit 2; }
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
command -v python3 >/dev/null || { echo "python3 tidak ada" >&2; exit 3; }
sq() { python3 "$HERE/sqlq.py" "$@"; }

mkdir -p "$TO"
TO_ABS="$(cd "$TO" && pwd -P)"
if [ -n "${ULTIWA_LIVE_DATA_DIR:-}" ] && [ -d "$ULTIWA_LIVE_DATA_DIR" ]; then
  LIVE_ABS="$(cd "$ULTIWA_LIVE_DATA_DIR" && pwd -P)"
  if [ "$TO_ABS" = "$LIVE_ABS" ] && [ "$LIVE_OK" != "1" ]; then
    echo "TOLAK: --to menunjuk data LIVE. Hentikan layanan lalu ulangi dengan --konfirmasi-live." >&2
    exit 5
  fi
fi

# 1. Checksum arsip.
if [ -f "$ARSIP.sha256" ]; then
  ( cd "$(dirname "$ARSIP")" && sha256sum -c --quiet "$(basename "$ARSIP").sha256" ) \
    || { echo "GAGAL: checksum arsip tidak cocok" >&2; exit 4; }
else
  echo "PERINGATAN: $ARSIP.sha256 tidak ada, checksum arsip dilewati" >&2
fi

# 2. Ekstrak ke area sementara & verifikasi isi.
TMP="$(mktemp -d "${TMPDIR:-/tmp}/ultiwa-restore.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
tar -xzf "$ARSIP" -C "$TMP" || { echo "GAGAL: arsip tidak bisa diekstrak" >&2; exit 4; }
SRC="$(find "$TMP" -mindepth 1 -maxdepth 1 -type d -name 'ultiwa-backup-*' | head -n1)"
[ -n "$SRC" ] || { echo "GAGAL: struktur arsip tidak dikenal" >&2; exit 4; }
( cd "$SRC" && sha256sum -c --quiet MANIFEST.sha256 ) || { echo "GAGAL: MANIFEST tidak cocok" >&2; exit 4; }
[ "$(sq check "$SRC/ultiwa.sqlite")" = "ok" ] \
  || { echo "GAGAL: integrity_check database arsip" >&2; exit 4; }

# 3. Siapkan target (pindahkan data lama, jangan hapus).
DB="$TO_ABS/storage/app/ultiwa.sqlite"
if [ -e "$DB" ]; then
  [ "$FORCE" = "1" ] || { echo "TOLAK: $DB sudah ada (pakai --force; data lama dipindah, bukan dihapus)" >&2; exit 5; }
  LAMA="$TO_ABS/.sebelum-restore-$(date +%Y%m%d-%H%M%S)"
  mkdir -p "$LAMA/storage/app"
  mv "$TO_ABS"/storage/app/ultiwa.sqlite* "$LAMA/storage/app/" 2>/dev/null || true
  for d in storage/app/pengetahuan wa-credentials wa-status; do
    if [ -e "$TO_ABS/$d" ]; then mkdir -p "$LAMA/$(dirname "$d")"; mv "$TO_ABS/$d" "$LAMA/$d"; fi
  done
  if [ "$ENV" = "1" ] && [ -f "$TO_ABS/.env" ]; then cp -a "$TO_ABS/.env" "$LAMA/.env"; fi
  echo "data lama dipindah ke $LAMA"
fi

# 4. Pasang.
mkdir -p "$TO_ABS/storage/app"
cp -a "$SRC/ultiwa.sqlite" "$DB"
[ -d "$SRC/pengetahuan" ] && cp -a "$SRC/pengetahuan" "$TO_ABS/storage/app/pengetahuan"
[ -d "$SRC/wa-credentials" ] && cp -a "$SRC/wa-credentials" "$TO_ABS/wa-credentials"
[ -d "$SRC/wa-status" ] && cp -a "$SRC/wa-status" "$TO_ABS/wa-status"
if [ "$ENV" = "1" ]; then
  if [ -f "$SRC/env" ]; then cp -a "$SRC/env" "$TO_ABS/.env"; chmod 600 "$TO_ABS/.env"; else echo "arsip tidak memuat env" >&2; fi
fi

# 5. Verifikasi pasca-pasang.
[ "$(sq check "$DB")" = "ok" ] || { echo "GAGAL: integrity_check hasil restore" >&2; exit 4; }
echo "OK restore ke $TO_ABS: tabel=$(sq scalar "$DB" "select count(*) from sqlite_master where type='table'") usaha=$(sq scalar "$DB" 'select count(*) from usaha' || echo '?')"
