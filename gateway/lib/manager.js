// NomorManager: satu proses gateway memegang banyak nomor unofficial.
// Socket WA dibuat lewat factory yang disuntik (`buatSocket`) supaya test
// bisa memakai socket palsu (PRD §11) dan produksi memakai Baileys asli.
//
// Aturan koneksi (pelajaran DANWA, PRD §6/§7):
// - 440 (connectionReplaced): berhenti total — nomor lain memegang sesi ini.
// - 428 (connectionClosed): putus jaringan biasa, reconnect seperti kode lain.
// - 401/403/405/411/515 berulang (>= maksKodeManual): needs-manual.
// - Kode lain / tanpa kode: reconnecting dengan jeda pendek; setelah
//   maksPercobaanCepat kali gagal beruntun -> slow-retry (jeda panjang).
// - Satu nomor hanya boleh punya satu entri aktif; start kedua ditolak.
// - Nomor pada `nomorDitolak` (daftar konfigurasi, saat ini kosong) tidak
//   akan pernah dimulai.
import fs from 'node:fs';
import path from 'node:path';

export const KODE_MANUAL = new Set([401, 403, 405, 411, 440, 515]);

export class GalatGateway extends Error {
  constructor(kode, pesan) {
    super(pesan || kode);
    this.kode = kode;
  }
}

function kodePutus(update) {
  const err = update?.lastDisconnect?.error;
  return err?.output?.statusCode ?? err?.statusCode ?? err?.status ?? null;
}

export class NomorManager {
  constructor({
    buatSocket,
    panel = null,
    dirStatus = null,
    dirSesi = null,
    nomorDitolak = [],
    jedaReconnectMs = 5_000,
    jedaSlowRetryMs = 15 * 60_000,
    maksPercobaanCepat = 3,
    maksKodeManual = 2,
    batasLogoutMs = 3_000,
  } = {}) {
    if (typeof buatSocket !== 'function') throw new Error('buatSocket wajib');
    this.buatSocket = buatSocket;
    this.panel = panel;
    this.dirStatus = dirStatus;
    this.dirSesi = dirSesi;
    this.batasLogoutMs = batasLogoutMs;
    this.nomorDitolak = new Set(nomorDitolak);
    this.jedaReconnectMs = jedaReconnectMs;
    this.jedaSlowRetryMs = jedaSlowRetryMs;
    this.maksPercobaanCepat = maksPercobaanCepat;
    this.maksKodeManual = maksKodeManual;
    this.entri = new Map(); // nomor -> entri
    this.terkirim = new Map(); // `${nomor}|${key}` -> hasil kirim (dedupe)
  }

  ringkasan(e) {
    return {
      nomor: e.nomor,
      status: e.status,
      qr: e.qr,
      pairing_code: e.pairing_code,
      sejak: e.sejak,
      alasan: e.alasan,
      percobaan: e.percobaan,
    };
  }

  daftar() {
    return [...this.entri.values()].map((e) => this.ringkasan(e));
  }

  status(nomor) {
    const e = this.entri.get(nomor);
    return e ? this.ringkasan(e) : null;
  }

  #tulisStatus(e) {
    if (this.dirStatus) {
      try {
        fs.mkdirSync(this.dirStatus, { recursive: true });
        fs.writeFileSync(
          path.join(this.dirStatus, `${e.nomor}.json`),
          JSON.stringify(this.ringkasan(e), null, 2),
        );
      } catch (err) {
        console.error(`[gateway] gagal menulis status ${e.nomor}:`, err?.message || err);
      }
    }
    if (this.panel) {
      // Sengaja tidak di-await: laporan status tidak boleh menahan koneksi.
      Promise.resolve(this.panel.laporStatus({ nomor: e.nomor, status: e.status })).catch(() => {});
    }
  }

  #setStatus(e, status, extra = {}) {
    e.status = status;
    e.sejak = Date.now();
    if ('qr' in extra) e.qr = extra.qr;
    if ('pairing_code' in extra) e.pairing_code = extra.pairing_code;
    if ('alasan' in extra) e.alasan = extra.alasan;
    this.#tulisStatus(e);
  }

  #aktif(e) {
    return e && !e.berhenti && ['qr', 'connected', 'reconnecting', 'slow-retry'].includes(e.status);
  }

  async mulai(nomor, { pairing = false } = {}) {
    if (this.nomorDitolak.has(nomor)) {
      throw new GalatGateway('nomor-ditolak', 'Nomor ditolak: dipakai sistem lain');
    }
    const lama = this.entri.get(nomor);
    if (this.#aktif(lama)) {
      throw new GalatGateway('sudah-aktif', 'Nomor sudah aktif di gateway ini');
    }
    const e = {
      nomor,
      status: 'reconnecting',
      qr: null,
      pairing_code: null,
      sejak: Date.now(),
      alasan: null,
      percobaan: 0,
      kodeManual: new Map(),
      socket: null,
      timer: null,
      berhenti: false,
    };
    this.entri.set(nomor, e);
    this.#tulisStatus(e);
    await this.#sambung(e);
    if (pairing) {
      await this.kode(nomor).catch(() => null);
    }
    return this.ringkasan(e);
  }

  async #sambung(e) {
    if (e.berhenti) return;
    const handlers = {
      onUpdate: (u) => this.#update(e, u),
      onPesan: (p) => this.#teruskanPesan(e, p),
    };
    e.socket = await this.buatSocket(e.nomor, handlers);
  }

  #teruskanPesan(e, p) {
    if (!this.panel) return;
    Promise.resolve(this.panel.kirimPesan({ nomor: e.nomor, ...p })).catch(() => {});
  }

  #jadwalSambung(e, jeda) {
    if (e.timer) clearTimeout(e.timer);
    e.timer = setTimeout(() => {
      e.timer = null;
      this.#sambung(e).catch((err) => {
        console.error(`[gateway] sambung ulang ${e.nomor} gagal:`, err?.message || err);
        this.#gagalSambung(e, null);
      });
    }, jeda);
    e.timer.unref?.();
  }

  #gagalSambung(e, kode) {
    if (e.berhenti) return;
    if (kode === 440) {
      e.berhenti = true;
      this.#setStatus(e, 'needs-manual', { alasan: 'connection-replaced', qr: null });
      return;
    }
    if (kode != null && KODE_MANUAL.has(kode)) {
      const n = (e.kodeManual.get(kode) || 0) + 1;
      e.kodeManual.set(kode, n);
      if (n >= this.maksKodeManual) {
        e.berhenti = true;
        this.#setStatus(e, 'needs-manual', { alasan: `kode-${kode}`, qr: null });
        return;
      }
      this.#setStatus(e, 'reconnecting', { alasan: `kode-${kode}` });
      this.#jadwalSambung(e, this.jedaReconnectMs);
      return;
    }
    e.percobaan += 1;
    if (e.percobaan > this.maksPercobaanCepat) {
      e.percobaan = 0;
      this.#setStatus(e, 'slow-retry', { alasan: kode ? `kode-${kode}` : null });
      this.#jadwalSambung(e, this.jedaSlowRetryMs);
    } else {
      this.#setStatus(e, 'reconnecting', { alasan: kode ? `kode-${kode}` : null });
      this.#jadwalSambung(e, this.jedaReconnectMs);
    }
  }

  #update(e, update) {
    if (e.berhenti) return;
    if (update.qr) {
      this.#setStatus(e, 'qr', { qr: update.qr });
    }
    if (update.connection === 'open') {
      e.percobaan = 0;
      e.kodeManual.clear();
      this.#setStatus(e, 'connected', { qr: null, pairing_code: null, alasan: null });
    } else if (update.connection === 'close') {
      this.#gagalSambung(e, kodePutus(update));
    }
  }

  async kode(nomor) {
    const e = this.entri.get(nomor);
    if (!e || !e.socket) throw new GalatGateway('tidak-terhubung', 'Nomor tidak terhubung ke gateway');
    if (typeof e.socket.requestPairingCode !== 'function') {
      throw new GalatGateway('tidak-didukung', 'Socket tidak mendukung pairing code');
    }
    const kode = await e.socket.requestPairingCode(nomor);
    this.#setStatus(e, e.status, { pairing_code: kode });
    return kode;
  }

  async kirim(nomor, tujuan, isi, idempotencyKey) {
    const kunci = `${nomor}|${idempotencyKey || ''}`;
    if (idempotencyKey && this.terkirim.has(kunci)) {
      return this.terkirim.get(kunci);
    }
    const e = this.entri.get(nomor);
    if (!e || e.status !== 'connected' || !e.socket) {
      throw new GalatGateway('tidak-terhubung', 'Nomor tidak terhubung ke gateway');
    }
    const hasil = await e.socket.sendMessage(`${tujuan}@s.whatsapp.net`, { text: isi });
    const ringkas = { id: hasil?.key?.id || `wa-${idempotencyKey || Date.now()}` };
    if (idempotencyKey) this.terkirim.set(kunci, ringkas);
    return ringkas;
  }

  async daftarGrup(nomor) {
    const e = this.entri.get(nomor);
    if (!e || e.status !== 'connected' || !e.socket) {
      throw new GalatGateway('tidak-terhubung', 'Nomor tidak terhubung ke gateway');
    }
    if (typeof e.socket.groupFetchAllParticipating !== 'function') {
      throw new GalatGateway('tidak-didukung', 'Socket tidak mendukung daftar grup');
    }
    const semua = await e.socket.groupFetchAllParticipating();
    return Object.entries(semua || {}).map(([jid, meta]) => ({
      jid,
      nama: meta?.subject || meta?.name || null,
      peserta: Array.isArray(meta?.participants) ? meta.participants.length : 0,
    }));
  }

  async kirimGrup(nomor, jid, isi, idempotencyKey) {
    // Kunci dedupe diberi awalan grup| supaya tidak bentrok dengan kirim 1-on-1.
    const kunci = `${nomor}|grup|${jid}|${idempotencyKey || ''}`;
    if (idempotencyKey && this.terkirim.has(kunci)) {
      return this.terkirim.get(kunci);
    }
    const e = this.entri.get(nomor);
    if (!e || e.status !== 'connected' || !e.socket) {
      throw new GalatGateway('tidak-terhubung', 'Nomor tidak terhubung ke gateway');
    }
    // JID grup dipakai apa adanya (sudah berakhiran @g.us).
    const hasil = await e.socket.sendMessage(jid, { text: isi });
    const ringkas = { id: hasil?.key?.id || `wa-${idempotencyKey || Date.now()}` };
    if (idempotencyKey) this.terkirim.set(kunci, ringkas);
    return ringkas;
  }

  async berhenti(nomor, { hapusSesi = false } = {}) {
    const e = this.entri.get(nomor);
    if (e) {
      e.berhenti = true;
      if (e.timer) clearTimeout(e.timer);
      try {
        if (hapusSesi && typeof e.socket?.logout === 'function') {
          // Logout dibatasi waktu: pada sesi mati (mis. needs-manual yang
          // socketnya terus dibuat ulang) logout() bisa menggantung
          // selamanya — itu tidak boleh memblokir penghapusan sesi.
          await Promise.race([
            e.socket.logout(),
            new Promise((resolve) => {
              const t = setTimeout(resolve, this.batasLogoutMs);
              t.unref?.();
            }),
          ]);
        }
      } catch { /* sesi mungkin sudah mati */ }
      try { e.socket?.end?.(new Error('dihentikan')); } catch { /* abaikan */ }
      this.entri.delete(nomor);
    }
    // Pembersihan hapusSesi berjalan WALAU tidak ada entri hidup (mis.
    // Hapus diklik setelah Putuskan): berkas status + kredensial sisa
    // tetap harus hilang, kalau tidak nomor "terhapus" hidup lagi saat
    // gateway restart (pemulihan boot memindai dirSesi).
    if (hapusSesi && this.dirStatus) {
      try { fs.rmSync(path.join(this.dirStatus, `${nomor}.json`), { force: true }); } catch { /* abaikan */ }
    }
    if (hapusSesi && this.dirSesi) {
      try { fs.rmSync(path.join(this.dirSesi, nomor), { recursive: true, force: true }); } catch { /* abaikan */ }
    }
    return !!e;
  }
}
