import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { NomorManager } from '../lib/manager.js';
import { buatServer } from '../lib/http.js';

const TOKEN = 'token-uji-http';

let server;
let base;
let pabrikDaftar;

function pabrikPalsu() {
  pabrikDaftar = [];
  return async (nomor, handlers) => {
    const sock = {
      nomor,
      handlers,
      terkirimGrup: [],
      async sendMessage(jid, isi) { this.terkirimGrup.push({ jid, isi }); return { key: { id: 'ID1' } }; },
      async requestPairingCode() { return 'KODE1234'; },
      async groupFetchAllParticipating() {
        return { '120363111@g.us': { id: '120363111@g.us', subject: 'Grup HTTP', participants: [{ id: 'a' }, { id: 'b' }] } };
      },
      async logout() {},
      end() {},
    };
    pabrikDaftar.push(sock);
    return sock;
  };
}

before(async () => {
  const dirStatus = fs.mkdtempSync(path.join(os.tmpdir(), 'wabotlearning-http-'));
  const manager = new NomorManager({
    buatSocket: pabrikPalsu(),
    panel: { async kirimPesan() {}, async laporStatus() {} },
    dirStatus,
    nomorDitolak: ['620000000001'],
    jedaReconnectMs: 10,
    jedaSlowRetryMs: 25,
  });
  server = buatServer({ manager, token: TOKEN });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  base = `http://127.0.0.1:${server.address().port}`;
});

after(async () => {
  await new Promise((r) => server.close(r));
});

async function panggil(pathname, { method = 'GET', token, body } = {}) {
  const headers = { 'content-type': 'application/json' };
  if (token) headers['x-gateway-token'] = token;
  const res = await fetch(base + pathname, {
    method,
    headers,
    body: body ? JSON.stringify(body) : undefined,
  });
  return { status: res.status, json: await res.json().catch(() => null) };
}

test('tanpa token -> 401; /sehat terbuka', async () => {
  const r = await panggil('/nomor');
  assert.equal(r.status, 401);
  const s = await panggil('/sehat');
  assert.equal(s.status, 200);
  assert.equal(s.json.data.sehat, true);
});

test('token benar: mulai tautan, status, daftar, hapus', async () => {
  const mulai = await panggil('/nomor', { method: 'POST', token: TOKEN, body: { nomor: '628111000111' } });
  assert.equal(mulai.status, 200);
  pabrikDaftar[0].handlers.onUpdate({ qr: 'QR-HTTP' });
  const st = await panggil('/nomor/628111000111/status', { token: TOKEN });
  assert.equal(st.status, 200);
  assert.equal(st.json.data.status, 'qr');
  assert.equal(st.json.data.qr, 'QR-HTTP');
  const daftar = await panggil('/nomor', { token: TOKEN });
  assert.equal(daftar.json.data.length, 1);
  const hapus = await panggil('/nomor/628111000111', { method: 'DELETE', token: TOKEN });
  assert.equal(hapus.status, 200);
  const kosong = await panggil('/nomor', { token: TOKEN });
  assert.equal(kosong.json.data.length, 0);
});

test('grup lewat HTTP: daftar + kirim-grup + dedupe, token wajib', async () => {
  const mulai = await panggil('/nomor', { method: 'POST', token: TOKEN, body: { nomor: '628111000222' } });
  assert.equal(mulai.status, 200);
  const sock = pabrikDaftar[pabrikDaftar.length - 1];
  sock.handlers.onUpdate({ connection: 'open' });

  const tanpaToken = await panggil('/nomor/628111000222/grup');
  assert.equal(tanpaToken.status, 401);
  const daftar = await panggil('/nomor/628111000222/grup', { token: TOKEN });
  assert.equal(daftar.status, 200);
  assert.deepEqual(daftar.json.data, [{ jid: '120363111@g.us', nama: 'Grup HTTP', peserta: 2 }]);

  const kirim1 = await panggil('/nomor/628111000222/kirim-grup', {
    method: 'POST', token: TOKEN,
    body: { jid: '120363111@g.us', isi: 'report grup', idempotency_key: 'report-1' },
  });
  assert.equal(kirim1.status, 200);
  const kirim2 = await panggil('/nomor/628111000222/kirim-grup', {
    method: 'POST', token: TOKEN,
    body: { jid: '120363111@g.us', isi: 'report grup', idempotency_key: 'report-1' },
  });
  assert.equal(kirim2.status, 200);
  assert.equal(sock.terkirimGrup.length, 1);
  assert.equal(sock.terkirimGrup[0].jid, '120363111@g.us');
  const kosong = await panggil('/nomor/628111000222/kirim-grup', {
    method: 'POST', token: TOKEN, body: { jid: '120363111@g.us' },
  });
  assert.equal(kosong.status, 422);
  await panggil('/nomor/628111000222', { method: 'DELETE', token: TOKEN });
});

test('putus lewat HTTP: sesi berhenti, nomor hilang dari daftar, bisa mulai lagi', async () => {
  const mulai = await panggil('/nomor', { method: 'POST', token: TOKEN, body: { nomor: '628111000333' } });
  assert.equal(mulai.status, 200);
  const tanpaToken = await panggil('/nomor/628111000333/putus', { method: 'POST' });
  assert.equal(tanpaToken.status, 401);
  const putus = await panggil('/nomor/628111000333/putus', { method: 'POST', token: TOKEN });
  assert.equal(putus.status, 200);
  assert.equal(putus.json.data.terputus, true);
  const st = await panggil('/nomor/628111000333/status', { token: TOKEN });
  assert.equal(st.status, 404);
  // Putus idempoten: nomor tanpa entri pun dibalas 200.
  const putusLagi = await panggil('/nomor/628111000333/putus', { method: 'POST', token: TOKEN });
  assert.equal(putusLagi.status, 200);
  const mulaiLagi = await panggil('/nomor', { method: 'POST', token: TOKEN, body: { nomor: '628111000333' } });
  assert.equal(mulaiLagi.status, 200);
  await panggil('/nomor/628111000333', { method: 'DELETE', token: TOKEN });
});

test('nomor pada daftar tolak ditolak lewat HTTP 422', async () => {
  const r = await panggil('/nomor', { method: 'POST', token: TOKEN, body: { nomor: '620000000001' } });
  assert.equal(r.status, 422);
  assert.match(r.json.message, /ditolak/);
});
