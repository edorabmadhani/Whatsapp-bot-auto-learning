# ULTIWA — Peta rencana kerja

Spec: [`docs/PRD.md`](../../PRD.md)

PRD ULTIWA mencakup beberapa subsistem yang bisa dibangun dan diuji sendiri-sendiri, jadi pekerjaan
dipecah menjadi beberapa rencana. Setiap rencana menghasilkan perangkat lunak yang jalan dan teruji.

Semua Rencana 1–7 sudah ditulis rinci dan SELESAI dieksekusi (4 Des 2026). Push GitHub DEFERRED ke satu sync final setelah audit pasca-Rencana 7 (aturan pemilik 2026-12-04 20:09).

| # | Rencana | Hasil yang bisa dicoba | Bagian PRD |
|---|---|---|---|
| 1 | **Fondasi + spike** ([rinci](2026-12-04-ultiwa-p1-fondasi.md)) — ✅ SELESAI | Binary Laravel Rust di Linux, login Google satu superadmin, pintu darurat, Pengaturan (mode jalur, mode usaha, nomor pemilik, key Kirim terenkripsi), panel ozorapanel tersaji, `/mcp` dengan tool `ringkasan`, paket VPS dan VM MUSE, laporan `docs/SPIKE.md` | §4 no. 1–3, 11–12; §7; §8 pagar; §9.3–9.5 |
| 2 | Usaha + nomor official + Percakapan ([rinci](2026-12-04-ultiwa-p2-usaha-percakapan.md)) — ✅ SELESAI | CRUD usaha (patuh mode usaha), nomor official dari akun Kirim, kontrak jalur (`PesanMasuk`, `KirimPesan`), webhook Kirim, kotak masuk, balas dengan konfirmasi, aturan jendela 24 jam dan template | §3.1–3.3, §4 no. 5, §9.2 |
| 3 | Gateway unofficial (Node + Baileys) ([rinci](2026-12-04-ultiwa-p3-gateway-baileys.md)) — ✅ SELESAI | Tambah nomor lewat QR atau pairing code, status per nomor, slow-retry, fallback versi 405, pesan 1-on-1 unofficial masuk ke kotak masuk yang sama. Pelajaran DANWA dibawa: `HttpsProxyAgent` (default import) + CA egress di VM MUSE, pin versi WA, webhook ke panel lewat 127.0.0.1, penjaga satu nomor satu gateway (428), dan layanan `gateway` masuk `start-ultiwa.sh` + cek status nomor di `ultiwa-health.sh` | §4 no. 4, §6, §7 gateway, §9.3 |
| 4 | Auto-reply + bank jawaban + data live ([rinci](2026-12-04-ultiwa-p4-autoreply-bank-ai.md)) — ✅ SELESAI | Aturan OSC (handoff, bank ≥80%, AI), jeda per chat, penjaga "masih dipakai sistem lama", bank per usaha, placeholder dari MCP usaha, provider AI | §4 no. 6–7, §6 dua mesin |
| 5 | Latihan & ujian ([rinci](2026-12-04-ultiwa-p5-latihan-ujian.md)) — ✅ SELESAI | Bot siswa + juri, koreksi masuk ke bank | §4 no. 8 |
| 6 | Grup + report harian ([rinci](2026-12-04-ultiwa-p6-grup-report.md)) — ✅ SELESAI | Pilih grup, rekam, jadwal report per grup, draf ke WA pemilik, posting ke grup setelah disetujui | §4 no. 9 |
| 7 | Ringkasan + MCP lengkap + rilis ([rinci](2026-12-04-ultiwa-p7-ringkasan-mcp-rilis.md)) — ✅ SELESAI | Halaman Ringkasan, semua tool MCP §9.5 dengan jejak audit, paket pasang final, runbook | §4 no. 10, 12; §9.5 |

Gerbang: Rencana 2 baru dimulai setelah `docs/SPIKE.md` (Rencana 1, Task 10) menyatakan semua syarat
lolos. Kalau ada syarat yang gagal, pemilik memilih jalan berikutnya (PRD §8).
