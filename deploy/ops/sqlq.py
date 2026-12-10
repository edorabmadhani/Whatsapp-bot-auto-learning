#!/usr/bin/env python3
"""Helper SQLite untuk skrip ops (tanpa CLI sqlite3; hanya stdlib).

  sqlq.py backup SRC DST          snapshot konsisten (API backup SQLite, aman saat WAL aktif)
  sqlq.py check FILE [quick]      cetak "ok" atau pesan galat integrity/quick check
  sqlq.py scalar FILE SQL [ro]    cetak kolom pertama baris pertama; exit 1 bila galat
  sqlq.py exec FILE               jalankan skrip SQL dari stdin (dipakai uji)
"""
import sqlite3
import sys


def main(argv):
    if len(argv) < 3:
        print(__doc__, file=sys.stderr)
        return 2
    cmd = argv[1]
    if cmd == "backup":
        src = sqlite3.connect(argv[2], timeout=20)
        dst = sqlite3.connect(argv[3])
        with dst:
            src.backup(dst)
        dst.close()
        src.close()
        return 0
    if cmd == "check":
        db = sqlite3.connect(argv[2], timeout=20)
        pragma = "quick_check" if len(argv) > 3 and argv[3] == "quick" else "integrity_check"
        rows = db.execute(f"PRAGMA {pragma}").fetchall()
        print("ok" if rows == [("ok",)] else "; ".join(str(r[0]) for r in rows))
        return 0
    if cmd == "scalar":
        ro = len(argv) > 4 and argv[4] == "ro"
        uri = f"file:{argv[2]}?mode=ro" if ro else argv[2]
        try:
            db = sqlite3.connect(uri, timeout=3, uri=ro)
            row = db.execute(argv[3]).fetchone()
        except sqlite3.Error:
            return 1
        if row is not None:
            print(row[0])
        return 0
    if cmd == "exec":
        db = sqlite3.connect(argv[2], timeout=20)
        db.executescript(sys.stdin.read())
        db.close()
        return 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
