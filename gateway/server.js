// Gateway unofficial WaBotLearning — titik masuk.
// Mendengar HANYA di 127.0.0.1 (tidak pernah publik), diautentikasi
// GATEWAY_TOKEN bersama dengan panel. Sesi Baileys per nomor hidup di
// WA_CRED_DIR (di luar repo); status per nomor di WA_STATUS_DIR.
import fs from 'node:fs';
import path from 'node:path';

import { NomorManager } from './lib/manager.js';
import { KlienPanel } from './lib/panel.js';
import { buatServer } from './lib/http.js';
import { buatFactoryBaileys } from './lib/baileys.js';

// Keputusan pemilik 2026-12-05: satu nomor BOLEH dipakai dua gateway
// sekaligus sebagai linked device terpisah (maks 4 companion, kredensial
// sendiri-sendiri) — tidak ada daftar nomor terlarang di gateway ini.
// Pengamannya di panel: nomor baru mulai nonaktif (record-only).

// Token dibaca dari env GATEWAY_TOKEN, atau dari berkas env yang ditunjuk
// GATEWAY_TOKEN_FILE (jalur deploy: token TIDAK boleh lewat argv proses,
// karena supervisor mencatat argv ke log).
let token = process.env.GATEWAY_TOKEN || '';
if (!token && process.env.GATEWAY_TOKEN_FILE) {
  try {
    const isi = fs.readFileSync(process.env.GATEWAY_TOKEN_FILE, 'utf8');
    token = isi.match(/^GATEWAY_TOKEN=(.+)$/m)?.[1]?.trim() || '';
  } catch { /* ditangani pesan di bawah */ }
}
if (!token) {
  console.error('[gateway] GATEWAY_TOKEN kosong — gateway menolak jalan tanpa token bersama.');
  process.exit(1);
}

const port = Number(process.env.GATEWAY_PORT || 13716);
const dirSesi = process.env.WA_CRED_DIR || path.resolve('wa-credentials');
const dirStatus = process.env.WA_STATUS_DIR || path.resolve('wa-status');
fs.mkdirSync(dirSesi, { recursive: true });
fs.mkdirSync(dirStatus, { recursive: true });

const panel = new KlienPanel({
  base: process.env.PANEL_INTERNAL_URL || 'http://127.0.0.1:9010',
  token,
});

const manager = new NomorManager({
  buatSocket: buatFactoryBaileys({ dirSesi }),
  panel,
  dirStatus,
  dirSesi,
  nomorDitolak: [],
});

const server = buatServer({ manager, token });
server.listen(port, '127.0.0.1', async () => {
  console.log(`[gateway] WaBotLearning mendengar di 127.0.0.1:${port}`);
  // Pulihkan nomor yang sesinya sudah ada (PRD §4 no.4: tersambung lagi
  // sendiri setelah restart).
  for (const entri of fs.readdirSync(dirSesi, { withFileTypes: true })) {
    if (!entri.isDirectory()) continue;
    const nomor = entri.name;
    if (!fs.existsSync(path.join(dirSesi, nomor, 'creds.json'))) continue;
    console.log(`[gateway] memulihkan sesi ${nomor}`);
    manager.mulai(nomor).catch((e) => console.error(`[gateway] pulihkan ${nomor} gagal:`, e?.message || e));
  }
});

for (const sinyal of ['SIGTERM', 'SIGINT']) {
  process.on(sinyal, () => {
    server.close(() => process.exit(0));
    setTimeout(() => process.exit(0), 3000).unref();
  });
}
