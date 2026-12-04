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
      async sendMessage() { return { key: { id: 'ID1' } }; },
      async requestPairingCode() { return 'KODE1234'; },
      async logout() {},
      end() {},
    };
    pabrikDaftar.push(sock);
    return sock;
  };
}

before(async () => {
  const dirStatus = fs.mkdtempSync(path.join(os.tmpdir(), 'ultiwa-http-'));
  const manager = new NomorManager({
    buatSocket: pabrikPalsu(),
    panel: { async kirimPesan() {}, async laporStatus() {} },
    dirStatus,
    nomorDitolak: ['6285110504778'],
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

test('nomor DANWA ditolak lewat HTTP 422', async () => {
  const r = await panggil('/nomor', { method: 'POST', token: TOKEN, body: { nomor: '6285110504778' } });
  assert.equal(r.status, 422);
  assert.match(r.json.message, /ditolak/);
});
