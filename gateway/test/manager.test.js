import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { NomorManager } from '../lib/manager.js';

const tunggu = (ms) => new Promise((r) => setTimeout(r, ms));

function panelPalsu() {
  return {
    pesan: [],
    status: [],
    async kirimPesan(p) { this.pesan.push(p); return { diterima: true }; },
    async laporStatus(p) { this.status.push(p); return { diterima: true }; },
  };
}

function pabrikPalsu() {
  const daftar = [];
  const buat = async (nomor, handlers) => {
    const sock = {
      nomor,
      handlers,
      terkirim: [],
      logoutDipanggil: false,
      async sendMessage(jid, isi) {
        this.terkirim.push({ jid, isi });
        return { key: { id: `ID${this.terkirim.length}` } };
      },
      async requestPairingCode() { return 'KODE1234'; },
      async groupFetchAllParticipating() {
        return {
          '120363111@g.us': { id: '120363111@g.us', subject: 'Grup Satu', participants: [{ id: 'a' }, { id: 'b' }, { id: 'c' }] },
          '120363222@g.us': { id: '120363222@g.us', subject: 'Grup Dua', participants: [{ id: 'a' }] },
        };
      },
      async logout() { this.logoutDipanggil = true; },
      end() {},
    };
    daftar.push(sock);
    return sock;
  };
  return { buat, daftar };
}

function manajerUji(extra = {}) {
  const panel = panelPalsu();
  const pabrik = pabrikPalsu();
  const dirStatus = fs.mkdtempSync(path.join(os.tmpdir(), 'wabotlearning-status-'));
  const m = new NomorManager({
    buatSocket: pabrik.buat,
    panel,
    dirStatus,
    nomorDitolak: ['620000000001'],
    jedaReconnectMs: 10,
    jedaSlowRetryMs: 25,
    maksPercobaanCepat: 2,
    maksKodeManual: 2,
    ...extra,
  });
  return { m, panel, pabrik, dirStatus };
}

test('tautan mulai -> status qr membawa string QR + berkas status tertulis', async () => {
  const { m, pabrik, dirStatus } = manajerUji();
  await m.mulai('628111000111');
  pabrik.daftar[0].handlers.onUpdate({ qr: 'QR-UJI-123' });
  const s = m.status('628111000111');
  assert.equal(s.status, 'qr');
  assert.equal(s.qr, 'QR-UJI-123');
  const berkas = JSON.parse(fs.readFileSync(path.join(dirStatus, '628111000111.json'), 'utf8'));
  assert.equal(berkas.status, 'qr');
});

test('open -> connected + status dilaporkan ke panel', async () => {
  const { m, pabrik, panel } = manajerUji();
  await m.mulai('628111000111');
  pabrik.daftar[0].handlers.onUpdate({ connection: 'open' });
  assert.equal(m.status('628111000111').status, 'connected');
  assert.ok(panel.status.some((p) => p.nomor === '628111000111' && p.status === 'connected'));
});

test('putus kode bisa-coba-lagi -> reconnecting lalu slow-retry', async () => {
  const { m, pabrik } = manajerUji();
  await m.mulai('628111000111');
  pabrik.daftar[0].handlers.onUpdate({ connection: 'open' });
  const putus = { connection: 'close', lastDisconnect: { error: { output: { statusCode: 408 } } } };
  pabrik.daftar[0].handlers.onUpdate(putus);
  assert.equal(m.status('628111000111').status, 'reconnecting');
  await tunggu(30); // socket pengganti dibuat
  assert.equal(pabrik.daftar.length, 2);
  pabrik.daftar[1].handlers.onUpdate(putus);
  await tunggu(30);
  assert.equal(pabrik.daftar.length, 3);
  pabrik.daftar[2].handlers.onUpdate(putus);
  // percobaan cepat habis -> slow-retry
  assert.equal(m.status('628111000111').status, 'slow-retry');
  await m.berhenti('628111000111');
});

test('405 berulang -> needs-manual dan berhenti mencoba', async () => {
  const { m, pabrik } = manajerUji();
  await m.mulai('628111000111');
  const putus405 = { connection: 'close', lastDisconnect: { error: { output: { statusCode: 405 } } } };
  pabrik.daftar[0].handlers.onUpdate(putus405);
  await tunggu(30);
  assert.equal(pabrik.daftar.length, 2); // satu percobaan ulang cepat (515/405 pertama)
  pabrik.daftar[1].handlers.onUpdate(putus405);
  assert.equal(m.status('628111000111').status, 'needs-manual');
  const jumlah = pabrik.daftar.length;
  await tunggu(40);
  assert.equal(pabrik.daftar.length, jumlah); // tidak ada socket baru
});

test('440 connectionReplaced -> berhenti total, tanpa reconnect', async () => {
  const { m, pabrik } = manajerUji();
  await m.mulai('628111000111');
  pabrik.daftar[0].handlers.onUpdate({ connection: 'open' });
  pabrik.daftar[0].handlers.onUpdate({
    connection: 'close',
    lastDisconnect: { error: { output: { statusCode: 440 } } },
  });
  assert.equal(m.status('628111000111').status, 'needs-manual');
  assert.equal(m.status('628111000111').alasan, 'connection-replaced');
  await tunggu(40);
  assert.equal(pabrik.daftar.length, 1);
});

test('428 connectionClosed -> reconnect, bukan berhenti', async () => {
  const { m, pabrik } = manajerUji();
  await m.mulai('628111000111');
  pabrik.daftar[0].handlers.onUpdate({ connection: 'open' });
  pabrik.daftar[0].handlers.onUpdate({
    connection: 'close',
    lastDisconnect: { error: { output: { statusCode: 428 } } },
  });
  assert.equal(m.status('628111000111').status, 'reconnecting');
  await tunggu(40);
  assert.equal(pabrik.daftar.length, 2);
  await m.berhenti('628111000111');
});

test('pesan masuk 1-on-1 diteruskan ke panel; grup diteruskan dengan grup=true', async () => {
  const { m, pabrik, panel } = manajerUji();
  await m.mulai('628111000111');
  const h = pabrik.daftar[0].handlers;
  h.onPesan({ pengirim: '628222333444', grup: false, grup_id: null, nama_grup: null, teks: 'halo', media: null, waktu: 1700000000, id_eksternal: 'm1', nama_kontak: 'Budi' });
  h.onPesan({ pengirim: '628222333444', grup: true, grup_id: '120363@g.us', nama_grup: 'Grup Uji', teks: 'hai grup', media: null, waktu: 1700000001, id_eksternal: 'm2', nama_kontak: 'Budi' });
  assert.equal(panel.pesan.length, 2);
  assert.equal(panel.pesan[0].nomor, '628111000111');
  assert.equal(panel.pesan[0].grup, false);
  assert.equal(panel.pesan[1].grup, true);
  assert.equal(panel.pesan[1].grup_id, '120363@g.us');
  assert.equal(panel.pesan[1].nama_grup, 'Grup Uji');
});

test('kirim dedupe berdasarkan idempotency_key', async () => {
  const { m, pabrik } = manajerUji();
  await m.mulai('628111000111');
  pabrik.daftar[0].handlers.onUpdate({ connection: 'open' });
  const a = await m.kirim('628111000111', '628222333444', 'halo', 'key-1');
  const b = await m.kirim('628111000111', '628222333444', 'halo', 'key-1');
  assert.deepEqual(a, b);
  assert.equal(pabrik.daftar[0].terkirim.length, 1);
  assert.equal(pabrik.daftar[0].terkirim[0].jid, '628222333444@s.whatsapp.net');
  await assert.rejects(() => m.kirim('628999888777', '628222333444', 'x', 'key-2'), (e) => e.kode === 'tidak-terhubung');
});

test('daftar grup dari socket: jid, nama, hitungan peserta', async () => {
  const { m, pabrik } = manajerUji();
  await m.mulai('628111000111');
  pabrik.daftar[0].handlers.onUpdate({ connection: 'open' });
  const grup = await m.daftarGrup('628111000111');
  assert.deepEqual(grup, [
    { jid: '120363111@g.us', nama: 'Grup Satu', peserta: 3 },
    { jid: '120363222@g.us', nama: 'Grup Dua', peserta: 1 },
  ]);
  await assert.rejects(() => m.daftarGrup('628999888777'), (e) => e.kode === 'tidak-terhubung');
});

test('kirim grup: JID apa adanya + dedupe idempotency_key', async () => {
  const { m, pabrik } = manajerUji();
  await m.mulai('628111000111');
  pabrik.daftar[0].handlers.onUpdate({ connection: 'open' });
  const a = await m.kirimGrup('628111000111', '120363111@g.us', 'isi report', 'report-7');
  const b = await m.kirimGrup('628111000111', '120363111@g.us', 'isi report', 'report-7');
  assert.deepEqual(a, b);
  assert.equal(pabrik.daftar[0].terkirim.length, 1);
  assert.equal(pabrik.daftar[0].terkirim[0].jid, '120363111@g.us');
  assert.deepEqual(pabrik.daftar[0].terkirim[0].isi, { text: 'isi report' });
  // Key sama dengan kirim 1-on-1 tidak bentrok (ruang kunci berbeda).
  await m.kirim('628111000111', '628222333444', 'halo', 'report-7');
  assert.equal(pabrik.daftar[0].terkirim.length, 2);
  await assert.rejects(
    () => m.kirimGrup('628999888777', '120363111@g.us', 'x', 'k'),
    (e) => e.kode === 'tidak-terhubung',
  );
});

test('nomor pada daftar tolak ditolak; start kedua untuk nomor aktif ditolak', async () => {
  const { m } = manajerUji();
  await assert.rejects(() => m.mulai('620000000001'), (e) => e.kode === 'nomor-ditolak');
  await m.mulai('628111000111');
  await assert.rejects(() => m.mulai('628111000111'), (e) => e.kode === 'sudah-aktif');
  await m.berhenti('628111000111');
});

test('pairing code diminta lewat socket dan tersimpan di status', async () => {
  const { m } = manajerUji();
  await m.mulai('628111000111', { pairing: true });
  assert.equal(m.status('628111000111').pairing_code, 'KODE1234');
});

test('berhenti hapusSesi TANPA entri hidup: status + kredensial sisa tetap terhapus', async () => {
  // Kasus Hapus diklik setelah Putuskan: tidak ada entri di manager,
  // tapi berkas status + direktori kredensial sisa tidak boleh tertinggal
  // (kalau tidak, nomor bangkit lagi saat gateway restart).
  const dirSesi = fs.mkdtempSync(path.join(os.tmpdir(), 'wabotlearning-sesi-'));
  const { m, dirStatus } = manajerUji({ dirSesi });
  const nomor = '628111000999';
  fs.mkdirSync(path.join(dirSesi, nomor), { recursive: true });
  fs.writeFileSync(path.join(dirSesi, nomor, 'creds.json'), '{}');
  fs.writeFileSync(path.join(dirStatus, `${nomor}.json`), '{"status":"connected"}');
  const hasil = await m.berhenti(nomor, { hapusSesi: true });
  assert.equal(hasil, false); // memang tidak ada entri hidup
  assert.ok(!fs.existsSync(path.join(dirStatus, `${nomor}.json`)), 'berkas status harus terhapus');
  assert.ok(!fs.existsSync(path.join(dirSesi, nomor)), 'direktori kredensial harus terhapus');
});

test('berhenti TANPA hapusSesi (putuskan): entri berhenti, kredensial DIPERTAHANKAN', async () => {
  const dirSesi = fs.mkdtempSync(path.join(os.tmpdir(), 'wabotlearning-sesi-'));
  const { m, pabrik } = manajerUji({ dirSesi });
  const nomor = '628111000111';
  fs.mkdirSync(path.join(dirSesi, nomor), { recursive: true });
  fs.writeFileSync(path.join(dirSesi, nomor, 'creds.json'), '{}');
  await m.mulai(nomor);
  pabrik.daftar[0].handlers.onUpdate({ connection: 'open' });
  assert.equal(m.status(nomor).status, 'connected');
  const hasil = await m.berhenti(nomor, { hapusSesi: false });
  assert.equal(hasil, true);
  assert.equal(m.status(nomor), null);
  assert.equal(pabrik.daftar[0].logoutDipanggil, false, 'putuskan tidak boleh logout');
  assert.ok(fs.existsSync(path.join(dirSesi, nomor, 'creds.json')), 'kredensial harus tetap ada');
  // Sambungkan ulang dari kredensial yang sama: entri baru bisa dibuat.
  await m.mulai(nomor);
  pabrik.daftar[1].handlers.onUpdate({ connection: 'open' });
  assert.equal(m.status(nomor).status, 'connected');
  await m.berhenti(nomor);
});

test('berhenti hapusSesi: logout menggantung dibatasi waktu, status + kredensial terhapus', async () => {
  const dirSesi = fs.mkdtempSync(path.join(os.tmpdir(), 'wabotlearning-sesi-'));
  const buatSocketGantung = async (nomor, handlers) => ({
    nomor,
    handlers,
    async sendMessage() { return { key: { id: 'X' } }; },
    async requestPairingCode() { return 'KODE'; },
    // Logout sesi mati: tidak pernah selesai — berhenti() tidak boleh
    // ikut menggantung karenanya.
    async logout() { return new Promise(() => {}); },
    end() {},
  });
  const { m, dirStatus } = manajerUji({ buatSocket: buatSocketGantung, dirSesi, batasLogoutMs: 50 });
  const nomor = '628111000111';
  fs.mkdirSync(path.join(dirSesi, nomor), { recursive: true });
  fs.writeFileSync(path.join(dirSesi, nomor, 'creds.json'), '{}');
  await m.mulai(nomor);
  assert.ok(fs.existsSync(path.join(dirStatus, `${nomor}.json`)));
  const t0 = Date.now();
  const hasil = await m.berhenti(nomor, { hapusSesi: true });
  const durasi = Date.now() - t0;
  assert.equal(hasil, true);
  assert.ok(durasi < 2000, `berhenti harus selesai dalam batas waktu, aktual ${durasi}ms`);
  assert.equal(m.status(nomor), null);
  assert.ok(!fs.existsSync(path.join(dirStatus, `${nomor}.json`)), 'berkas status harus terhapus');
  assert.ok(!fs.existsSync(path.join(dirSesi, nomor)), 'direktori kredensial harus terhapus');
});
