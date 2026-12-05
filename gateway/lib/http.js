// HTTP internal gateway: node:http polos, bind 127.0.0.1 (dilakukan server.js),
// semua rute (kecuali GET /sehat) wajib header x-gateway-token yang cocok
// dengan token bersama — dibandingkan constant-time lewat hash SHA-256.
import http from 'node:http';
import crypto from 'node:crypto';

import { GalatGateway } from './manager.js';

function tokenSama(a, b) {
  const da = crypto.createHash('sha256').update(String(a || '')).digest();
  const db = crypto.createHash('sha256').update(String(b || '')).digest();
  return crypto.timingSafeEqual(da, db);
}

function kirim(res, status, data, message = null) {
  const body = JSON.stringify({ success: status < 400, data, message });
  res.writeHead(status, { 'content-type': 'application/json' });
  res.end(body);
}

function bacaBody(req) {
  return new Promise((resolve, reject) => {
    const potong = [];
    let ukuran = 0;
    req.on('data', (c) => {
      ukuran += c.length;
      if (ukuran > 1_000_000) { reject(new Error('body terlalu besar')); req.destroy(); return; }
      potong.push(c);
    });
    req.on('end', () => {
      const teks = Buffer.concat(potong).toString('utf8');
      if (!teks) return resolve({});
      try { resolve(JSON.parse(teks)); } catch { reject(new Error('JSON tidak valid')); }
    });
    req.on('error', reject);
  });
}

const STATUS_GALAT = {
  'nomor-ditolak': 422,
  'sudah-aktif': 409,
  'tidak-terhubung': 422,
  'tidak-didukung': 422,
  'tidak-ditemukan': 404,
};

export function buatServer({ manager, token }) {
  return http.createServer(async (req, res) => {
    const url = new URL(req.url, 'http://127.0.0.1');
    const path = url.pathname;
    try {
      if (req.method === 'GET' && path === '/sehat') {
        return kirim(res, 200, { sehat: true, jumlah_nomor: manager.daftar().length });
      }
      if (!tokenSama(req.headers['x-gateway-token'], token)) {
        return kirim(res, 401, null, 'Token gateway tidak valid');
      }

      if (req.method === 'POST' && path === '/nomor') {
        const body = await bacaBody(req);
        const nomor = String(body.nomor || '').replace(/\D/g, '');
        if (!nomor) return kirim(res, 422, null, 'Nomor wajib diisi');
        const hasil = await manager.mulai(nomor, { pairing: !!body.pairing });
        return kirim(res, 200, hasil);
      }
      if (req.method === 'GET' && path === '/nomor') {
        return kirim(res, 200, manager.daftar());
      }
      const cocokStatus = path.match(/^\/nomor\/(\d+)\/status$/);
      if (req.method === 'GET' && cocokStatus) {
        const s = manager.status(cocokStatus[1]);
        if (!s) return kirim(res, 404, null, 'Nomor tidak ditemukan di gateway');
        return kirim(res, 200, s);
      }
      const cocokKode = path.match(/^\/nomor\/(\d+)\/kode$/);
      if (req.method === 'POST' && cocokKode) {
        const kode = await manager.kode(cocokKode[1]);
        return kirim(res, 200, { nomor: cocokKode[1], pairing_code: kode });
      }
      const cocokKirim = path.match(/^\/nomor\/(\d+)\/kirim$/);
      if (req.method === 'POST' && cocokKirim) {
        const body = await bacaBody(req);
        if (!body.tujuan || !body.isi) return kirim(res, 422, null, 'tujuan dan isi wajib diisi');
        const hasil = await manager.kirim(cocokKirim[1], String(body.tujuan), String(body.isi), body.idempotency_key || null);
        return kirim(res, 200, hasil);
      }
      const cocokGrup = path.match(/^\/nomor\/(\d+)\/grup$/);
      if (req.method === 'GET' && cocokGrup) {
        const hasil = await manager.daftarGrup(cocokGrup[1]);
        return kirim(res, 200, hasil);
      }
      const cocokKirimGrup = path.match(/^\/nomor\/(\d+)\/kirim-grup$/);
      if (req.method === 'POST' && cocokKirimGrup) {
        const body = await bacaBody(req);
        if (!body.jid || !body.isi) return kirim(res, 422, null, 'jid dan isi wajib diisi');
        const hasil = await manager.kirimGrup(cocokKirimGrup[1], String(body.jid), String(body.isi), body.idempotency_key || null);
        return kirim(res, 200, hasil);
      }
      const cocokPutus = path.match(/^\/nomor\/(\d+)\/putus$/);
      if (req.method === 'POST' && cocokPutus) {
        // Putuskan SAJA: sesi berhenti, kredensial DIPERTAHANKAN — nomor
        // bisa disambungkan ulang tanpa QR selama kredensial masih sah.
        await manager.berhenti(cocokPutus[1], { hapusSesi: false });
        return kirim(res, 200, { nomor: cocokPutus[1], terputus: true });
      }
      const cocokHapus = path.match(/^\/nomor\/(\d+)$/);
      if (req.method === 'DELETE' && cocokHapus) {
        await manager.berhenti(cocokHapus[1], { hapusSesi: true });
        return kirim(res, 200, { nomor: cocokHapus[1], terhapus: true });
      }
      return kirim(res, 404, null, 'Tidak ditemukan');
    } catch (e) {
      if (e instanceof GalatGateway) {
        return kirim(res, STATUS_GALAT[e.kode] || 500, null, e.message);
      }
      console.error('[gateway] galat http:', e?.message || e);
      return kirim(res, 500, null, 'Galat internal gateway');
    }
  });
}
