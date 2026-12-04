import { createFileRoute } from '@tanstack/react-router'
import { Bot, Link2, Plus, Power, PowerOff, RefreshCw, Save, Trash2, Zap } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KolomForm } from '@/components/form/kolom'
import { IsiKonfirmasi, KeadaanKosong, Konfirmasi, PemicuKonfirmasi } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import { type Daftar, type FungsiAi, type ProviderAi, formatWaktu, minta } from '@/lib/ultiwa-api'

export const Route = createFileRoute('/_app/pengaturan-ai')({
  component: HalamanPengaturanAi,
})

const PRESET = ['claude', 'codex', 'antigravity', 'grok'] as const
const LABEL_PRESET: Record<string, string> = {
  claude: 'Claude',
  codex: 'ChatGPT',
  grok: 'X (Grok)',
  antigravity: 'Antigravity',
}
const FUNGSI = ['balas', 'siswa', 'juri', 'report'] as const

/** Daftar model terdeteksi dengan kotak pencarian (permintaan pemilik
 * 2026-12-04): filter klien substring case-insensitive saat mengetik;
 * klik chip memilih model itu. Dipakai di kartu provider (→ model tes)
 * dan di pemilih model Fungsi AI. */
function DaftarModel({ model, onPilih }: { model: string[]; onPilih: (m: string) => void }) {
  const [cari, setCari] = useState('')
  const tampil = model.filter((m) => m.toLowerCase().includes(cari.trim().toLowerCase()))
  return (
    <div className="space-y-1">
      <Masukan
        placeholder="Cari model…"
        value={cari}
        onChange={(e) => setCari(e.target.value)}
        className="w-56"
        aria-label="Cari model"
      />
      <div className="flex max-h-28 flex-wrap gap-1 overflow-y-auto">
        {tampil.map((m) => (
          <button
            key={m}
            type="button"
            onClick={() => onPilih(m)}
            className="rounded-md border px-2 py-0.5 text-xs hover:bg-accent"
          >
            {m}
          </button>
        ))}
        {tampil.length === 0 ? <span className="text-xs text-muted-foreground">Tidak ada model yang cocok.</span> : null}
      </div>
    </div>
  )
}

function HalamanPengaturanAi() {
  const [daftar, setDaftar] = useState<ProviderAi[]>([])
  const [fungsi, setFungsi] = useState<FungsiAi[]>([])
  const [nama, setNama] = useState('')
  const [metode, setMetode] = useState<'api_key' | 'oauth'>('api_key')
  const [preset, setPreset] = useState<string>('claude')
  const [baseUrl, setBaseUrl] = useState('')
  const [apiKey, setApiKey] = useState('')
  const [sibuk, setSibuk] = useState(false)
  const [modelTes, setModelTes] = useState<Record<number, string>>({})
  const [modelTerdeteksi, setModelTerdeteksi] = useState<Record<number, { model: string[]; sumber: string }>>({})
  const [sibukAksi, setSibukAksi] = useState<string | null>(null)
  const [kodeManual, setKodeManual] = useState<Record<number, string>>({})
  const [pilihan, setPilihan] = useState<Record<string, { provider: string; model: string }>>({})

  const muat = useCallback(async () => {
    try {
      const [p, f] = await Promise.all([
        minta<Daftar<ProviderAi>>('/api/provider-ai?per_halaman=100'),
        minta<{ items: FungsiAi[] }>('/api/fungsi-ai'),
      ])
      setDaftar(p.items)
      setFungsi(f.items)
      const awal: Record<string, { provider: string; model: string }> = {}
      for (const x of f.items) {
        awal[x.fungsi] = { provider: x.provider_ai_id ? String(x.provider_ai_id) : '', model: x.model ?? '' }
      }
      setPilihan(awal)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Provider AI tidak bisa dimuat')
    }
  }, [])

  useEffect(() => {
    void muat()
  }, [muat])

  async function tambah() {
    if (!nama.trim()) return
    setSibuk(true)
    try {
      await minta('/api/provider-ai', {
        method: 'POST',
        body: JSON.stringify({
          nama: nama.trim(),
          metode_auth: metode,
          jenis_preset: metode === 'oauth' ? preset : 'custom',
          base_url: metode === 'api_key' ? baseUrl.trim() || null : null,
          api_key: metode === 'api_key' ? apiKey || null : null,
        }),
      })
      setNama('')
      setApiKey('')
      toast.success('Provider ditambahkan.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menambah provider')
    } finally {
      setSibuk(false)
    }
  }

  async function aksi(p: ProviderAi, jalur: string, pesanSukses: string) {
    setSibuk(true)
    try {
      const hasil = await minta<Record<string, unknown>>(jalur, {
        method: 'POST',
        body: JSON.stringify({ model: modelTes[p.id] ?? '' }),
      })
      toast.success(`${pesanSukses}: ${JSON.stringify(hasil)}`)
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Aksi gagal')
    } finally {
      setSibuk(false)
    }
  }

  async function deteksiModel(p: ProviderAi) {
    setSibukAksi(`${p.id}:deteksi`)
    try {
      const hasil = await minta<{ model: string[]; sumber?: string }>(`/api/provider-ai/${p.id}/deteksi-model`, {
        method: 'POST',
        body: JSON.stringify({}),
      })
      setModelTerdeteksi({ ...modelTerdeteksi, [p.id]: { model: hasil.model ?? [], sumber: hasil.sumber ?? 'live' } })
      toast.success(
        `${hasil.model?.length ?? 0} model ditemukan untuk ${p.nama} (sumber: ${hasil.sumber ?? 'live'}). Pilih lewat kolom model di Tes / Fungsi AI.`,
      )
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Deteksi model gagal')
    } finally {
      setSibukAksi(null)
    }
  }

  async function cekAkun(p: ProviderAi) {
    setSibukAksi(`${p.id}:cek`)
    try {
      const hasil = await minta<ProviderAi>(`/api/provider-ai/${p.id}/cek-akun`, {
        method: 'POST',
        body: JSON.stringify({}),
      })
      toast.success(
        `Akun ${p.preset_label ?? p.nama} terhubung${hasil.akun_email ? `: ${hasil.akun_email}` : ''}.`,
      )
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Cek akun gagal')
      await muat()
    } finally {
      setSibukAksi(null)
    }
  }

  async function refreshAkun(p: ProviderAi) {
    setSibukAksi(`${p.id}:refresh`)
    try {
      await minta(`/api/provider-ai/${p.id}/refresh-akun`, { method: 'POST', body: JSON.stringify({}) })
      toast.success(`Token ${p.preset_label ?? p.nama} berhasil disegarkan.`)
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Refresh token gagal')
      await muat()
    } finally {
      setSibukAksi(null)
    }
  }

  async function tukarKode(p: ProviderAi) {
    const kode = (kodeManual[p.id] ?? '').trim()
    if (!kode) return
    setSibuk(true)
    try {
      await minta(`/api/provider-ai/${p.id}/oauth/kode`, {
        method: 'POST',
        body: JSON.stringify({ kode }),
      })
      setKodeManual({ ...kodeManual, [p.id]: '' })
      toast.success(`${p.preset_label ?? p.nama} terhubung.`)
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Penukaran kode gagal')
    } finally {
      setSibuk(false)
    }
  }

  async function putuskan(p: ProviderAi) {
    setSibuk(true)
    try {
      await minta(`/api/provider-ai/${p.id}/oauth/putuskan`, { method: 'POST', body: JSON.stringify({}) })
      toast.success('Koneksi OAuth diputuskan; token tersimpan dihapus.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal memutuskan koneksi')
    } finally {
      setSibuk(false)
    }
  }

  /** Nonaktifkan/Aktifkan: PATCH aktif — token & konfigurasi utuh. */
  async function alihAktif(p: ProviderAi, aktif: boolean) {
    setSibuk(true)
    try {
      await minta(`/api/provider-ai/${p.id}`, { method: 'PATCH', body: JSON.stringify({ aktif }) })
      toast.success(aktif ? 'Provider diaktifkan.' : 'Provider dinonaktifkan.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal mengubah status provider')
    } finally {
      setSibuk(false)
    }
  }

  /** Hapus: DELETE — provider hilang permanen dari server. */
  async function hapus(p: ProviderAi) {
    setSibuk(true)
    try {
      await minta(`/api/provider-ai/${p.id}`, { method: 'DELETE' })
      toast.success('Provider dihapus permanen.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menghapus provider')
    } finally {
      setSibuk(false)
    }
  }

  async function simpanFungsi(namaFungsi: string) {
    const p = pilihan[namaFungsi]
    if (!p) return
    setSibuk(true)
    try {
      await minta('/api/fungsi-ai', {
        method: 'PUT',
        body: JSON.stringify({
          fungsi: namaFungsi,
          provider_ai_id: p.provider ? Number(p.provider) : null,
          model: p.model || null,
        }),
      })
      toast.success(`Fungsi ${namaFungsi} disimpan.`)
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menyimpan fungsi AI')
    } finally {
      setSibuk(false)
    }
  }

  return (
    <div className="space-y-6">
      <Kartu>
        <KepalaKartu>
          <JudulKartu>Provider AI</JudulKartu>
          <DeskripsiKartu>
            Provider OpenAI-compatible (API key) atau akun langganan (OAuth). Rahasia hanya tampil tersamar.
          </DeskripsiKartu>
        </KepalaKartu>
        <IsiKartu className="space-y-4">
          {daftar.length === 0 ? (
            <KeadaanKosong judul="Belum ada provider" deskripsi="Tambahkan provider pertama di formulir bawah." />
          ) : (
            daftar.map((p) => (
              <div key={p.id} className="rounded-lg border p-4 space-y-2">
                <div className="flex items-center justify-between">
                  <strong>{p.nama}</strong>
                  <span className="text-sm text-muted-foreground">
                    {p.metode_auth === 'oauth' ? `OAuth · ${p.preset_label ?? p.jenis_preset ?? ''}` : 'API key'} — status:{' '}
                    {p.status_koneksi}
                    {p.aktif ? '' : ' (nonaktif)'}
                  </span>
                </div>
                <div className="text-sm text-muted-foreground">
                  {p.metode_auth === 'api_key' ? (
                    <>Base URL: {p.base_url ?? '—'} · API key: {p.api_key ?? '—'}</>
                  ) : (
                    <>
                      Token: {p.oauth_access ?? '—'} · Refresh: {p.oauth_refresh ?? '—'} · Kedaluwarsa:{' '}
                      {formatWaktu(p.oauth_kedaluwarsa_pada)}
                      <span className="block">
                        Akun: {p.akun_email ?? '—'}
                        {p.akun_nama ? ` (${p.akun_nama})` : ''} · Cek terakhir: {formatWaktu(p.terakhir_cek_pada)}
                      </span>
                      {!p.oauth_terkonfigurasi && (
                        <span className="block text-amber-600">
                          {p.oauth_alasan_belum ??
                            'Preset belum dikonfigurasi di server — menunggu pemilik mengisi kredensial client OAuth.'}
                        </span>
                      )}
                      {p.oauth_terkonfigurasi && p.oauth_varian === 'manual' && p.status_koneksi !== 'terhubung' && (
                        <span className="block">
                          Cara menghubungkan: klik Hubungkan (tab baru terbuka ke halaman persetujuan{' '}
                          {p.preset_label ?? 'vendor'}), setujui akses, lalu salin KODE otorisasi yang tampil — untuk
                          ChatGPT dan X (Grok), salin nilai <code>code=…</code> dari bilah alamat halaman localhost yang
                          gagal dimuat. Tempel kode itu (bukan token) di kolom di bawah, lalu klik Tukar kode.
                        </span>
                      )}
                    </>
                  )}
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <Masukan
                    placeholder="model untuk tes"
                    value={modelTes[p.id] ?? ''}
                    onChange={(e) => setModelTes({ ...modelTes, [p.id]: e.target.value })}
                    className="w-48"
                    list={`model-tes-${p.id}`}
                  />
                  <datalist id={`model-tes-${p.id}`}>
                    {(modelTerdeteksi[p.id]?.model ?? []).map((m) => (
                      <option key={m} value={m}>{m}</option>
                    ))}
                  </datalist>
                  <Tombol
                    ukuran="sm"
                    varian="garis"
                    onClick={() => void deteksiModel(p)}
                    disabled={sibukAksi === `${p.id}:deteksi`}
                  >
                    <RefreshCw className="mr-1 h-4 w-4" /> {sibukAksi === `${p.id}:deteksi` ? 'Mendeteksi…' : 'Deteksi model'}
                  </Tombol>
                  {modelTerdeteksi[p.id] ? (
                    <span className="text-xs text-muted-foreground">
                      {modelTerdeteksi[p.id]!.model.length} model (sumber: {modelTerdeteksi[p.id]!.sumber})
                    </span>
                  ) : null}
                </div>
                {modelTerdeteksi[p.id] ? (
                  <DaftarModel
                    model={modelTerdeteksi[p.id]!.model}
                    onPilih={(m) => setModelTes({ ...modelTes, [p.id]: m })}
                  />
                ) : null}
                <div className="flex flex-wrap items-center gap-2">
                  <Tombol ukuran="sm" varian="garis" onClick={() => void aksi(p, `/api/provider-ai/${p.id}/tes`, 'Tes provider')}>
                    <Zap className="mr-1 h-4 w-4" /> Tes
                  </Tombol>
                  {p.metode_auth === 'oauth' && (
                    <>
                      <a
                        href={`/api/provider-ai/${p.id}/oauth/mulai`}
                        target={p.oauth_varian === 'manual' ? '_blank' : undefined}
                        rel="noreferrer"
                      >
                        <Tombol ukuran="sm" varian="garis" disabled={!p.oauth_terkonfigurasi}>
                          <Link2 className="mr-1 h-4 w-4" /> {p.status_koneksi === 'terhubung' ? 'Hubungkan ulang' : 'Hubungkan'}
                        </Tombol>
                      </a>
                      {p.oauth_varian === 'manual' && p.oauth_terkonfigurasi && (
                        <>
                          <Masukan
                            placeholder="tempel kode otorisasi di sini"
                            value={kodeManual[p.id] ?? ''}
                            onChange={(e) => setKodeManual({ ...kodeManual, [p.id]: e.target.value })}
                            className="w-64"
                          />
                          <Tombol ukuran="sm" varian="garis" onClick={() => void tukarKode(p)} disabled={sibuk || !(kodeManual[p.id] ?? '').trim()}>
                            <Zap className="mr-1 h-4 w-4" /> Tukar kode
                          </Tombol>
                        </>
                      )}
                      {(p.status_koneksi === 'terhubung' || p.oauth_access) && (
                        <>
                          <Tombol
                            ukuran="sm"
                            varian="garis"
                            onClick={() => void cekAkun(p)}
                            disabled={sibukAksi === `${p.id}:cek`}
                          >
                            <Zap className="mr-1 h-4 w-4" /> {sibukAksi === `${p.id}:cek` ? 'Mengecek…' : 'Cek akun'}
                          </Tombol>
                          <Tombol
                            ukuran="sm"
                            varian="garis"
                            onClick={() => void refreshAkun(p)}
                            disabled={sibukAksi === `${p.id}:refresh`}
                          >
                            <RefreshCw className="mr-1 h-4 w-4" />{' '}
                            {sibukAksi === `${p.id}:refresh` ? 'Menyegarkan…' : 'Refresh token'}
                          </Tombol>
                          <Konfirmasi>
                            <PemicuKonfirmasi asChild>
                              <Tombol ukuran="sm" varian="garis" disabled={sibuk}>
                                <Trash2 className="mr-1 h-4 w-4" /> Putuskan
                              </Tombol>
                            </PemicuKonfirmasi>
                            <IsiKonfirmasi
                              judul={`Putuskan ${p.preset_label ?? p.nama}?`}
                              deskripsi="Token OAuth tersimpan dihapus. Fungsi AI yang memakai provider ini berhenti sampai akun dihubungkan ulang."
                              labelLanjut="Putuskan"
                              onLanjut={() => void putuskan(p)}
                            />
                          </Konfirmasi>
                        </>
                      )}
                    </>
                  )}
                  {p.aktif ? (
                    <Konfirmasi>
                      <PemicuKonfirmasi asChild>
                        <Tombol ukuran="sm" varian="garis" disabled={sibuk}>
                          <PowerOff className="mr-1 h-4 w-4" /> Nonaktifkan
                        </Tombol>
                      </PemicuKonfirmasi>
                      <IsiKonfirmasi
                        judul={`Nonaktifkan provider "${p.nama}"?`}
                        deskripsi="Provider tidak dipakai fungsi AI selama nonaktif. Token dan konfigurasi tetap tersimpan — aktifkan lagi kapan saja dari halaman ini."
                        labelLanjut="Nonaktifkan"
                        onLanjut={() => void alihAktif(p, false)}
                      />
                    </Konfirmasi>
                  ) : (
                    <Tombol ukuran="sm" varian="garis" disabled={sibuk} onClick={() => void alihAktif(p, true)}>
                      <Power className="mr-1 h-4 w-4" /> Aktifkan
                    </Tombol>
                  )}
                  <Konfirmasi>
                    <PemicuKonfirmasi asChild>
                      <Tombol ukuran="sm" varian="bahaya" disabled={sibuk}>
                        <Trash2 className="mr-1 h-4 w-4" /> Hapus
                      </Tombol>
                    </PemicuKonfirmasi>
                    <IsiKonfirmasi
                      judul={`Hapus provider "${p.nama}" secara permanen?`}
                      deskripsi={
                        p.metode_auth === 'oauth'
                          ? 'Provider beserta token OAuth tersimpan DIHAPUS PERMANEN dari server dan tidak bisa dikembalikan. Fungsi AI yang memakai provider ini berhenti. Untuk berhenti sementara, pakai Nonaktifkan.'
                          : 'Provider beserta API key tersimpan DIHAPUS PERMANEN dari server dan tidak bisa dikembalikan. Fungsi AI yang memakai provider ini berhenti. Untuk berhenti sementara, pakai Nonaktifkan.'
                      }
                      labelLanjut="Hapus"
                      onLanjut={() => void hapus(p)}
                    />
                  </Konfirmasi>
                </div>
              </div>
            ))
          )}
          <div className="grid gap-3 md:grid-cols-2">
            <KolomForm id="ai-1" label="Nama provider">
              <Masukan value={nama} onChange={(e) => setNama(e.target.value)} placeholder="mis. 9Router / Claude" />
            </KolomForm>
            <KolomForm id="ai-2" label="Metode">
              <select
                className="w-full rounded-md border bg-background px-3 py-2"
                value={metode}
                onChange={(e) => setMetode(e.target.value as 'api_key' | 'oauth')}
              >
                <option value="api_key">API key (OpenAI-compatible)</option>
                <option value="oauth">OAuth (akun langganan)</option>
              </select>
            </KolomForm>
            {metode === 'api_key' ? (
              <>
                <KolomForm id="ai-3" label="Base URL">
                  <Masukan value={baseUrl} onChange={(e) => setBaseUrl(e.target.value)} placeholder="https://…/v1" />
                </KolomForm>
                <KolomForm id="ai-4" label="API key">
                  <Masukan type="password" value={apiKey} onChange={(e) => setApiKey(e.target.value)} placeholder="tempel API key" />
                </KolomForm>
              </>
            ) : (
              <KolomForm id="ai-5" label="Preset langganan">
                <select
                  className="w-full rounded-md border bg-background px-3 py-2"
                  value={preset}
                  onChange={(e) => setPreset(e.target.value)}
                >
                  {PRESET.map((x) => (
                    <option key={x} value={x}>
                      {LABEL_PRESET[x]}
                    </option>
                  ))}
                </select>
              </KolomForm>
            )}
          </div>
          <Tombol onClick={() => void tambah()} disabled={sibuk || !nama.trim()}>
            <Plus className="mr-1 h-4 w-4" /> Tambah provider
          </Tombol>
        </IsiKartu>
      </Kartu>

      <Kartu>
        <KepalaKartu>
          <JudulKartu>
            <Bot className="mr-2 inline h-5 w-5" /> Fungsi AI
          </JudulKartu>
          <DeskripsiKartu>Setiap fungsi memilih provider + model sendiri (berlaku juga untuk provider OAuth).</DeskripsiKartu>
        </KepalaKartu>
        <IsiKartu className="space-y-3">
          {FUNGSI.map((namaFungsi) => {
            const saat = fungsi.find((f) => f.fungsi === namaFungsi)
            const p = pilihan[namaFungsi] ?? { provider: '', model: '' }
            return (
              <div key={namaFungsi} className="flex flex-wrap items-center gap-2">
                <span className="w-20 font-medium capitalize">{namaFungsi}</span>
                <select
                  className="rounded-md border bg-background px-3 py-2"
                  value={p.provider}
                  onChange={(e) => setPilihan({ ...pilihan, [namaFungsi]: { ...p, provider: e.target.value } })}
                >
                  <option value="">— belum diatur —</option>
                  {daftar.map((x) => (
                    <option key={x.id} value={x.id}>
                      {x.nama}
                    </option>
                  ))}
                </select>
                <Masukan
                  className="w-56"
                  placeholder="nama model"
                  value={p.model}
                  onChange={(e) => setPilihan({ ...pilihan, [namaFungsi]: { ...p, model: e.target.value } })}
                  list={`model-fungsi-${namaFungsi}`}
                />
                <datalist id={`model-fungsi-${namaFungsi}`}>
                  {(modelTerdeteksi[Number(p.provider)]?.model ?? []).map((m) => (
                    <option key={m} value={m}>{m}</option>
                  ))}
                </datalist>
                <Tombol ukuran="sm" onClick={() => void simpanFungsi(namaFungsi)} disabled={sibuk}>
                  <Save className="mr-1 h-4 w-4" /> Simpan
                </Tombol>
                {saat?.provider_ai_id ? null : <span className="text-sm text-muted-foreground">belum diatur</span>}
                {modelTerdeteksi[Number(p.provider)] ? (
                  <div className="w-full">
                    <DaftarModel
                      model={modelTerdeteksi[Number(p.provider)]!.model}
                      onPilih={(m) => setPilihan({ ...pilihan, [namaFungsi]: { ...p, model: m } })}
                    />
                  </div>
                ) : null}
              </div>
            )
          })}
        </IsiKartu>
      </Kartu>
    </div>
  )
}
