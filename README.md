# WaBotLearning

 [![Sponsor](https://img.shields.io/badge/Sponsor-%23EA4AA8?style=for-the-badge&logo=githubsponsors&logoColor=white)](https://github.com/sponsors/edorabmadhani)

Satu panel WhatsApp untuk usaha-usaha milik pemilik — menggantikan OSC (official via Kirim) dan DANWA (unofficial via Baileys) dalam satu login, satu panel, satu binary.

**Status:** Rencana 1–7 selesai (4 Des 2026).

![Tampilan panel](docs/screenshot-panel.png)

## Isi produk

- **Login Google** satu superadmin; pintu darurat tautan sekali pakai via CLI.
- **Nomor campuran:** official (Kirim / WhatsApp Cloud API, jendela 24 jam + template) dan unofficial (gateway Baileys: QR/pairing, status per nomor, slow-retry, fallback versi 405).
- **Percakapan** 1-on-1 gabungan semua nomor/jalur; balas dari panel dengan konfirmasi.
- **Auto-reply** per nomor: kata handoff/sensitif → serah terima; bank jawaban ≥80% + unit → jawaban bank (placeholder live dari sumber data usaha); selain itu AI. Provider AI: OpenAI-compatible (API key) + preset OAuth langganan; fungsi AI terpisah untuk `balas`, `siswa`, `juri`, `report`.
- **Latihan & ujian:** bot siswa vs bot juri; koreksi menjadi usulan bank.
- **Grup (unofficial):** pilih grup yang direkam, report harian terjadwal — report dikirim sebagai **DRAF ke WA pemilik** dan hanya terposting setelah disetujui (panel atau token MCP pemilik, dengan alasan + jejak audit).
- **Ringkasan:** beranda panel — hitungan hari ini (WIB), status semua nomor, report menunggu.
- **MCP server** (`POST /mcp`): 18 tool sesuai PRD §9.5 (10 baca + 8 ubah), token dari panel (hash SHA-256, cakupan baca/baca+ubah), semua panggilan tercatat di `jejak_mcp`, nomor pelanggan tersamar.

## Dokumen

- Spesifikasi: [docs/PRD.md](docs/PRD.md) · Spike: [docs/SPIKE.md](docs/SPIKE.md) · Audit: [docs/AUDIT.md](docs/AUDIT.md)
- Rencana kerja: [docs/superpowers/plans/](docs/superpowers/plans/) (roadmap + Rencana 1–7)
- Runbook VM MUSE: [deploy/muse/README.md](deploy/muse/README.md) · Otomasi penjaga: [deploy/muse/AUTOMATION.md](deploy/muse/AUTOMATION.md) · VPS: [deploy/vps/README.md](deploy/vps/README.md)

## Build & test

- Backend: `cd app && cargo test`
- Panel: `cd panel && pnpm test && pnpm build` (hasil build ke `app/public/`)
- Gateway: `cd gateway && npm test`
- Paket rilis Linux (musl statis): `scripts/build-linux.sh` → `dist/wabotlearning-linux-x86_64.tar.gz` (binary + public + gateway source + deploy scripts)
