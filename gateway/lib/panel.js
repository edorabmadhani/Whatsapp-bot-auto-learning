// Klien panel WaBotLearning: gateway mendorong pesan masuk + laporan status ke
// endpoint internal binary di 127.0.0.1 (PRD §7: tidak pernah URL publik).
// Kegagalan lapor TIDAK pernah melempar — gateway harus tetap hidup walau
// panel sedang restart.
export class KlienPanel {
  constructor({ base, token, fetchImpl } = {}) {
    this.base = (base || 'http://127.0.0.1:9010').replace(/\/$/, '');
    this.token = token || '';
    this.fetch = fetchImpl || globalThis.fetch;
  }

  async #post(path, payload) {
    try {
      const res = await this.fetch(this.base + path, {
        method: 'POST',
        headers: { 'content-type': 'application/json', 'x-gateway-token': this.token },
        body: JSON.stringify(payload),
      });
      return { ok: res.ok, status: res.status };
    } catch (e) {
      console.error(`[panel] POST ${path} gagal:`, e?.message || e);
      return { ok: false, status: 0 };
    }
  }

  kirimPesan(payload) {
    return this.#post('/internal/gateway/pesan', payload);
  }

  laporStatus(payload) {
    return this.#post('/internal/gateway/status', payload);
  }
}
