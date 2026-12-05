// Factory socket Baileys asli untuk NomorManager.
// Tambalan produksi dari DANWA (baca-saja sebagai acuan) yang dibawa ke sini:
//  (a) HttpsProxyAgent v5 sebagai DEFAULT import (named import merusak ESM
//      loader), diteruskan sebagai agent + fetchAgent — tanpa ini TLS ke
//      WhatsApp diintersep egress dan mati "wrong version number".
//  (b) Versi WA terbaru diambil LEWAT proxy dengan batas waktu keras, pin
//      cadangan bila gagal: versi bawaan pustaka 2.3000.1035194821 sudah
//      DITOLAK WhatsApp (putus 405). fetchLatestBaileysVersion() bawaan
//      TIDAK dipakai: ia memakai global fetch (undici) yang hanya menerima
//      dispatcher undici — bukan HttpsProxyAgent — dan tanpa timeout, jadi
//      di sandbox (egress langsung drop diam-diam) await-nya menggantung
//      selamanya dan socket tidak pernah dibuat: pairing stuck tanpa QR
//      dan tanpa error (kejadian 2026-12-05). Di sini URL + pola parse
//      yang sama diambil via https + HttpsProxyAgent, maks 10 detik.
import makeWASocket, {
  Browsers,
  useMultiFileAuthState,
  makeCacheableSignalKeyStore,
  isJidNewsletter,
  isJidStatusBroadcast,
} from 'baileys';
import HttpsProxyAgentPkg from 'https-proxy-agent';
import pino from 'pino';
import fs from 'node:fs';
import https from 'node:https';
import path from 'node:path';

const { HttpsProxyAgent } = HttpsProxyAgentPkg;

export const PIN_VERSI_WA = [2, 3000, 1056554060];

const WA_PROXY_URL = process.env.HTTPS_PROXY || process.env.https_proxy || '';
const waProxyAgent = WA_PROXY_URL ? new HttpsProxyAgent(WA_PROXY_URL) : undefined;

// URL yang sama dengan yang dipakai fetchLatestBaileysVersion() baileys.
const URL_VERSI_WA = 'https://raw.githubusercontent.com/WhiskeySockets/Baileys/master/src/Defaults/index.ts';
const BATAS_VERSI_MS = 10_000;

function ambilVersiTerbaru() {
  return new Promise((resolve) => {
    let selesai = false;
    const tuntaskan = (v) => {
      if (!selesai) {
        selesai = true;
        resolve(v);
      }
    };
    let req;
    try {
      req = https.get(URL_VERSI_WA, { agent: waProxyAgent, timeout: BATAS_VERSI_MS }, (res) => {
        if (res.statusCode !== 200) {
          res.resume();
          tuntaskan(null);
          return;
        }
        let data = '';
        res.setEncoding('utf8');
        res.on('data', (c) => {
          data += c;
        });
        res.on('end', () => {
          const m = data.match(/const version = \[(\d+),\s*(\d+),\s*(\d+)\]/);
          tuntaskan(m ? [Number(m[1]), Number(m[2]), Number(m[3])] : null);
        });
        res.on('error', () => tuntaskan(null));
      });
    } catch {
      tuntaskan(null);
      return;
    }
    req.on('timeout', () => {
      req.destroy();
      tuntaskan(null);
    });
    req.on('error', () => tuntaskan(null));
  });
}

// Resolusi versi WA yang TIDAK PERNAH menggantung: fetch terbaru lewat
// proxy (maks BATAS_VERSI_MS, dibalap timer keras), selain itu pin.
async function versiWa() {
  const v = await Promise.race([
    ambilVersiTerbaru().catch(() => null),
    new Promise((r) => setTimeout(() => r(null), BATAS_VERSI_MS)),
  ]);
  if (!v || v.join('.') === '2.3000.1035194821') return PIN_VERSI_WA;
  return v;
}

const logger = pino({ level: process.env.GATEWAY_LOG_LEVEL || 'warn' });

function teksDariPesan(message) {
  if (!message) return null;
  if (message.conversation) return message.conversation;
  if (message.extendedTextMessage?.text) return message.extendedTextMessage.text;
  for (const kunci of ['imageMessage', 'videoMessage', 'documentMessage']) {
    if (message[kunci]?.caption) return message[kunci].caption;
  }
  return null;
}

function mediaDariPesan(message) {
  if (!message) return null;
  for (const kunci of ['imageMessage', 'videoMessage', 'documentMessage', 'audioMessage', 'stickerMessage']) {
    if (message[kunci]) return { [kunci.replace('Message', '')]: true };
  }
  return null;
}

const angkaJid = (jid) => String(jid || '').split('@')[0].split(':')[0].replace(/\D/g, '');

export function buatFactoryBaileys({ dirSesi }) {
  const cacheNamaGrup = new Map();

  return async function buatSocketBaileys(nomor, handlers) {
    const dirNomor = path.join(dirSesi, nomor);
    fs.mkdirSync(dirNomor, { recursive: true });
    const { state, saveCreds } = await useMultiFileAuthState(dirNomor);

    const version = await versiWa();
    console.log(`[gateway] buat socket ${nomor} — versi WA ${version.join('.')}`);

    const sock = makeWASocket({
      version,
      logger,
      printQRInTerminal: false,
      auth: {
        creds: state.creds,
        keys: makeCacheableSignalKeyStore(state.keys, logger),
      },
      browser: Browsers.macOS('Safari'),
      markOnlineOnConnect: false,
      connectTimeoutMs: 30_000,
      keepAliveIntervalMs: 20_000,
      emitOwnEvents: false,
      retryRequestDelayMs: 2000,
      ...(waProxyAgent ? { agent: waProxyAgent, fetchAgent: waProxyAgent } : {}),
      shouldIgnoreJid: (jid) => isJidNewsletter(jid) || isJidStatusBroadcast(jid),
    });

    sock.ev.on('creds.update', saveCreds);
    sock.ev.on('connection.update', (update) => handlers.onUpdate(update));
    sock.ev.on('messages.upsert', async ({ messages, type }) => {
      if (type !== 'notify') return;
      for (const m of messages) {
        try {
          if (!m.message || m.key.fromMe) continue;
          const remoteJid = m.key.remoteJid || '';
          if (isJidNewsletter(remoteJid) || isJidStatusBroadcast(remoteJid)) continue;
          const grup = remoteJid.endsWith('@g.us');
          let namaGrup = null;
          if (grup) {
            namaGrup = cacheNamaGrup.get(remoteJid) || null;
            if (!namaGrup) {
              try {
                const meta = await sock.groupMetadata(remoteJid);
                namaGrup = meta?.subject || null;
                if (namaGrup) cacheNamaGrup.set(remoteJid, namaGrup);
              } catch { /* nama grup best-effort */ }
            }
          }
          const teks = teksDariPesan(m.message);
          const media = mediaDariPesan(m.message);
          if (!teks && !media) continue;
          handlers.onPesan({
            pengirim: angkaJid(grup ? m.key.participant || remoteJid : remoteJid),
            grup,
            grup_id: grup ? remoteJid : null,
            nama_grup: namaGrup,
            teks,
            media,
            waktu: Number(m.messageTimestamp) || Math.floor(Date.now() / 1000),
            id_eksternal: m.key.id || null,
            nama_kontak: m.pushName || null,
          });
        } catch (e) {
          console.error('[gateway] gagal memproses pesan masuk:', e?.message || e);
        }
      }
    });

    return {
      sendMessage: (jid, isi) => sock.sendMessage(jid, isi),
      groupFetchAllParticipating: () => sock.groupFetchAllParticipating(),
      requestPairingCode: async (n) => {
        if (state.creds.registered) throw new Error('Nomor sudah terdaftar — pairing code tidak tersedia');
        return sock.requestPairingCode(n);
      },
      logout: () => sock.logout(),
      end: (err) => sock.end(err),
      mentah: sock,
    };
  };
}
