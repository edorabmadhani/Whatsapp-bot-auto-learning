// Factory socket Baileys asli untuk NomorManager.
// Tambalan produksi dari DANWA (baca-saja sebagai acuan) yang dibawa ke sini:
//  (a) HttpsProxyAgent v5 sebagai DEFAULT import (named import merusak ESM
//      loader), diteruskan sebagai agent + fetchAgent — tanpa ini TLS ke
//      WhatsApp diintersep egress dan mati "wrong version number".
//  (b) fetchLatestBaileysVersion() dengan pin cadangan: versi bawaan pustaka
//      2.3000.1035194821 sudah DITOLAK WhatsApp (putus 405).
import makeWASocket, {
  Browsers,
  fetchLatestBaileysVersion,
  useMultiFileAuthState,
  makeCacheableSignalKeyStore,
  isJidNewsletter,
  isJidStatusBroadcast,
} from 'baileys';
import HttpsProxyAgentPkg from 'https-proxy-agent';
import pino from 'pino';
import fs from 'node:fs';
import path from 'node:path';

const { HttpsProxyAgent } = HttpsProxyAgentPkg;

export const PIN_VERSI_WA = [2, 3000, 1056554060];

const WA_PROXY_URL = process.env.HTTPS_PROXY || process.env.https_proxy || '';
const waProxyAgent = WA_PROXY_URL ? new HttpsProxyAgent(WA_PROXY_URL) : undefined;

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

    let { version } = await fetchLatestBaileysVersion().catch(() => ({ version: null }));
    if (!version || version.join('.') === '2.3000.1035194821') version = PIN_VERSI_WA;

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
