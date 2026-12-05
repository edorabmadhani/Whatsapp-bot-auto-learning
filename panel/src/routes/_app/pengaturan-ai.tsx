import { createFileRoute } from '@tanstack/react-router'
import {
  Bot,
  Check,
  ChevronDown,
  Ellipsis,
  Link2,
  Plus,
  Power,
  PowerOff,
  RefreshCw,
  Save,
  Trash2,
  Unlink,
  Zap,
} from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KolomForm } from '@/components/form/kolom'
import { PemilihModel } from '@/components/form/pemilih-model'
import { IsiKonfirmasi, KeadaanKosong, Konfirmasi } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import {
  Dropdown,
  IsiDropdown,
  ItemDropdown,
  PemisahDropdown,
  PemicuDropdown,
} from '@/components/ui/lapisan'
import { Lencana, type WarnaLencana } from '@/components/ui/lencana'
import { Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import { cn } from '@/lib/utils'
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
const FUNGSI = ['balas', 'siswa', 'juri', 'report', 'sinonim', 'ekstrak'] as const
const LABEL_FUNGSI: Record<string, string> = {
  balas: 'Balas',
  siswa: 'Siswa',
  juri: 'Juri',
  report: 'Report',
  sinonim: 'Sinonim',
  ekstrak: 'Ekstrak',
}

type Deteksi = { model: string[]; sumber: string; pada: number }
type JenisKonfirmasi = 'hapus' | 'nonaktif' | 'putuskan'

function warnaStatus(status: string): WarnaLencana {
  if (status === 'terhubung') return 'success'
  if (status === 'gagal') return 'danger'
  return 'netral'
}

function formatJam(epochMs: number): string {
  return new Date(epochMs).toLocaleTimeString('id-ID', {
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  })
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
  const [modelTerdeteksi, setModelTerdeteksi] = useState<Record<number, Deteksi>>({})
  const [sibukAksi, setSibukAksi] = useState<string | null>(null)
  const [kodeManual, setKodeManual] = useState<Record<number, string>>({})
  const [pilihan, setPilihan] = useState<Record<string, { provider: string; model: string }>>({})
  const [lihatDaftar, setLihatDaftar] = useState<Record<number, boolean>>({})
  const [tampilkanKode, setTampilkanKode] = useState<Record<number, boolean>>({})
  const [konfirmasi, setKonfirmasi] = useState<{ provider: ProviderAi; jenis: JenisKonfirmasi } | null>(null)

  const muat = useCallback(async () => {
    try {
      const [p, f] = await Promise.all([
        minta<Daftar<ProviderAi>>('/api/provider-ai?per_halaman=100'),
        minta<{ items: FungsiAi[] }>('/api/fungsi-ai'),
      ])
      setDaftar(p.items)
      setFungsi(f.items)
      // Daftar model hasil deteksi tersimpan di server — tampilkan lagi
      // tanpa pemilik harus menekan Deteksi model setiap kali halaman
      // dimuat (bug 2026-12-05). Deteksi manual menimpa daftar ini.
      const tersimpan: Record<number, Deteksi> = {}
      for (const x of p.items) {
        if (x.daftar_model?.length) {
          tersimpan[x.id] = {
            model: x.daftar_model,
            sumber: x.sumber_model ?? 'live',
            pada: (x.model_dideteksi_pada ?? 0) * 1000,
          }
        }
      }
      // Data server menimpa; hasil deteksi sesi ini yang belum
      // tercermin di respons daftar tidak dibuang.
      setModelTerdeteksi((lama) => ({ ...lama, ...tersimpan }))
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
      setModelTerdeteksi({
        ...modelTerdeteksi,
        [p.id]: { model: hasil.model ?? [], sumber: hasil.sumber ?? 'live', pada: Date.now() },
      })
      toast.success(`${hasil.model?.length ?? 0} model ditemukan untuk ${p.nama} (sumber: ${hasil.sumber ?? 'live'}).`)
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

  function jalankanKonfirmasi() {
    if (!konfirmasi) return
    const { provider: p, jenis } = konfirmasi
    setKonfirmasi(null)
    if (jenis === 'hapus') void hapus(p)
    else if (jenis === 'nonaktif') void alihAktif(p, false)
    else void putuskan(p)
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
            daftar.map((p) => {
              const deteksi = modelTerdeteksi[p.id]
              const terhubung = p.status_koneksi === 'terhubung'
              const bisaCek = p.metode_auth === 'oauth' && (terhubung || p.oauth_access)
              const manual = p.oauth_varian === 'manual'
              const grupKodeTerlihat =
                p.metode_auth === 'oauth' &&
                p.oauth_terkonfigurasi &&
                (!terhubung || tampilkanKode[p.id])
              return (
                <div key={p.id} className="space-y-3 rounded-lg border p-4">
                  {/* Kepala kartu provider: nama + status + menu aksi lain */}
                  <div className="flex items-start justify-between gap-3">
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-2">
                        <strong className="text-[15px]">{p.nama}</strong>
                        {!p.aktif ? (
                          <Lencana warna="netral" ukuran="sm">
                            nonaktif
                          </Lencana>
                        ) : null}
                      </div>
                      <p className="mt-0.5 text-xs text-muted-foreground">
                        {p.metode_auth === 'oauth'
                          ? `OAuth · ${p.preset_label ?? p.jenis_preset ?? ''}`
                          : 'API key · OpenAI-compatible'}
                      </p>
                    </div>
                    <div className="flex shrink-0 items-center gap-1.5">
                      <Lencana warna={warnaStatus(p.status_koneksi)} ukuran="sm">
                        {p.status_koneksi}
                      </Lencana>
                      <Dropdown>
                        <PemicuDropdown asChild>
                          <Tombol
                            varian="hantu"
                            ukuran="ikon-sm"
                            aria-label={`Aksi lain untuk ${p.nama}`}
                            disabled={sibuk}
                          >
                            <Ellipsis />
                          </Tombol>
                        </PemicuDropdown>
                        <IsiDropdown align="end">
                          {p.metode_auth === 'oauth' && p.oauth_terkonfigurasi && terhubung ? (
                            <ItemDropdown asChild>
                              <a
                                href={`/api/provider-ai/${p.id}/oauth/mulai`}
                                target={manual ? '_blank' : undefined}
                                rel="noreferrer"
                                onClick={() => setTampilkanKode({ ...tampilkanKode, [p.id]: true })}
                              >
                                <Link2 /> Hubungkan ulang
                              </a>
                            </ItemDropdown>
                          ) : null}
                          {bisaCek ? (
                            <ItemDropdown onSelect={() => setKonfirmasi({ provider: p, jenis: 'putuskan' })}>
                              <Unlink /> Putuskan
                            </ItemDropdown>
                          ) : null}
                          {p.aktif ? (
                            <ItemDropdown onSelect={() => setKonfirmasi({ provider: p, jenis: 'nonaktif' })}>
                              <PowerOff /> Nonaktifkan
                            </ItemDropdown>
                          ) : (
                            <ItemDropdown onSelect={() => void alihAktif(p, true)}>
                              <Power /> Aktifkan
                            </ItemDropdown>
                          )}
                          <PemisahDropdown />
                          <ItemDropdown bahaya onSelect={() => setKonfirmasi({ provider: p, jenis: 'hapus' })}>
                            <Trash2 /> Hapus
                          </ItemDropdown>
                        </IsiDropdown>
                      </Dropdown>
                    </div>
                  </div>

                  {/* Meta ringkas */}
                  <div className="space-y-1 text-sm text-muted-foreground">
                    {p.metode_auth === 'api_key' ? (
                      <p>
                        Base URL: {p.base_url ?? '—'} · API key: {p.api_key ?? '—'}
                      </p>
                    ) : (
                      <>
                        <p>
                          Token: {p.oauth_access ?? '—'} · Refresh: {p.oauth_refresh ?? '—'} · Kedaluwarsa:{' '}
                          {formatWaktu(p.oauth_kedaluwarsa_pada)}
                        </p>
                        <p>
                          Akun: {p.akun_email ?? '—'}
                          {p.akun_nama ? ` (${p.akun_nama})` : ''} · Cek terakhir:{' '}
                          {formatWaktu(p.terakhir_cek_pada)}
                        </p>
                        {!p.oauth_terkonfigurasi && (
                          <p className="text-amber-600">
                            {p.oauth_alasan_belum ??
                              'Preset belum dikonfigurasi di server — menunggu pemilik mengisi kredensial client OAuth.'}
                          </p>
                        )}
                        {p.oauth_terkonfigurasi && manual && !terhubung && (
                          <p>
                            Cara menghubungkan: klik Hubungkan (tab baru terbuka ke halaman persetujuan{' '}
                            {p.preset_label ?? 'vendor'}), setujui akses, lalu salin KODE otorisasi yang tampil —
                            untuk ChatGPT dan X (Grok), salin nilai <code>code=…</code> dari bilah alamat halaman
                            localhost yang gagal dimuat. Tempel kode itu (bukan token) di kolom di bawah, lalu klik
                            Tukar kode.
                          </p>
                        )}
                      </>
                    )}
                  </div>

                  {/* Grup hubungkan OAuth: tombol + tempel kode (varian manual) */}
                  {p.metode_auth === 'oauth' && (!terhubung || grupKodeTerlihat) ? (
                    <div className="flex flex-wrap items-center gap-2">
                      {!terhubung ? (
                        <a
                          href={`/api/provider-ai/${p.id}/oauth/mulai`}
                          target={manual ? '_blank' : undefined}
                          rel="noreferrer"
                        >
                          <Tombol ukuran="sm" varian="halus" disabled={!p.oauth_terkonfigurasi}>
                            <Link2 /> Hubungkan
                          </Tombol>
                        </a>
                      ) : null}
                      {grupKodeTerlihat && manual ? (
                        <div className="flex min-w-0 flex-1 items-center gap-2 sm:max-w-md">
                          <Masukan
                            placeholder="tempel kode otorisasi di sini"
                            value={kodeManual[p.id] ?? ''}
                            onChange={(e) => setKodeManual({ ...kodeManual, [p.id]: e.target.value })}
                            className="h-9 min-w-0 flex-1"
                            aria-label={`Kode otorisasi ${p.nama}`}
                          />
                          <Tombol
                            ukuran="sm"
                            varian="garis"
                            onClick={() => void tukarKode(p)}
                            disabled={sibuk || !(kodeManual[p.id] ?? '').trim()}
                          >
                            <Zap /> Tukar kode
                          </Tombol>
                        </div>
                      ) : null}
                    </div>
                  ) : null}

                  {/* Baris aksi utama */}
                  <div className="flex flex-wrap items-center gap-2 border-t border-border/70 pt-3">
                    <Tombol
                      ukuran="sm"
                      varian="garis"
                      onClick={() => void deteksiModel(p)}
                      disabled={sibukAksi === `${p.id}:deteksi`}
                    >
                      <RefreshCw /> {sibukAksi === `${p.id}:deteksi` ? 'Mendeteksi…' : 'Deteksi model'}
                    </Tombol>
                    <PemilihModel
                      className="w-full sm:w-60"
                      nilai={modelTes[p.id] ?? ''}
                      onUbah={(m) => setModelTes({ ...modelTes, [p.id]: m })}
                      pilihan={deteksi?.model ?? []}
                      placeholder="Model untuk tes"
                      ariaLabel={`Model untuk tes ${p.nama}`}
                    />
                    <Tombol
                      ukuran="sm"
                      varian="garis"
                      onClick={() => void aksi(p, `/api/provider-ai/${p.id}/tes`, 'Tes provider')}
                    >
                      <Zap /> Tes
                    </Tombol>
                    {bisaCek ? (
                      <>
                        <Tombol
                          ukuran="sm"
                          varian="garis"
                          onClick={() => void cekAkun(p)}
                          disabled={sibukAksi === `${p.id}:cek`}
                        >
                          <Zap /> {sibukAksi === `${p.id}:cek` ? 'Mengecek…' : 'Cek akun'}
                        </Tombol>
                        <Tombol
                          ukuran="sm"
                          varian="garis"
                          onClick={() => void refreshAkun(p)}
                          disabled={sibukAksi === `${p.id}:refresh`}
                        >
                          <RefreshCw /> {sibukAksi === `${p.id}:refresh` ? 'Menyegarkan…' : 'Refresh token'}
                        </Tombol>
                      </>
                    ) : null}
                  </div>

                  {/* Ringkasan hasil deteksi + daftar model (lipat) */}
                  {deteksi ? (
                    <div className="space-y-2">
                      <p className="flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted-foreground">
                        <span>
                          {deteksi.model.length} model · sumber: {deteksi.sumber}
                          {deteksi.pada > 0 ? ` · terakhir dideteksi ${formatJam(deteksi.pada)}` : ''}
                        </span>
                        <button
                          type="button"
                          onClick={() => setLihatDaftar({ ...lihatDaftar, [p.id]: !lihatDaftar[p.id] })}
                          aria-expanded={!!lihatDaftar[p.id]}
                          className="inline-flex items-center gap-0.5 font-semibold text-primary-kuat hover:underline"
                        >
                          {lihatDaftar[p.id] ? 'Sembunyikan daftar' : 'Lihat daftar'}
                          <ChevronDown
                            className={cn('size-3.5 transition-transform', lihatDaftar[p.id] && 'rotate-180')}
                            aria-hidden
                          />
                        </button>
                      </p>
                      {lihatDaftar[p.id] ? (
                        <div className="max-h-48 overflow-y-auto rounded-md border border-border/70 bg-muted/30 p-1">
                          {deteksi.model.map((m) => (
                            <button
                              key={m}
                              type="button"
                              onClick={() => setModelTes({ ...modelTes, [p.id]: m })}
                              className="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-sm transition-colors hover:bg-accent"
                            >
                              <span className="min-w-0 flex-1 truncate">{m}</span>
                              {modelTes[p.id] === m ? (
                                <Check className="size-4 shrink-0 text-primary-kuat" aria-hidden />
                              ) : null}
                            </button>
                          ))}
                        </div>
                      ) : null}
                    </div>
                  ) : null}
                </div>
              )
            })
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
            <Plus /> Tambah provider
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
        <IsiKartu className="space-y-2">
          {FUNGSI.map((namaFungsi) => {
            const saat = fungsi.find((f) => f.fungsi === namaFungsi)
            const p = pilihan[namaFungsi] ?? { provider: '', model: '' }
            const terpilih = daftar.find((x) => String(x.id) === p.provider)
            const tidakBisaChat = terpilih?.bisa_chat === false
            return (
              <div key={namaFungsi}>
                <div className="grid items-center gap-2 md:grid-cols-[4.5rem_minmax(10rem,14rem)_minmax(0,1fr)_auto]">
                  <span className="font-medium">
                    {LABEL_FUNGSI[namaFungsi] ?? namaFungsi}
                    {saat?.provider_ai_id ? null : (
                      <span className="block text-xs font-normal text-muted-foreground">belum diatur</span>
                    )}
                  </span>
                  <select
                    className="h-10 w-full rounded-md border bg-background px-3"
                    value={p.provider}
                    onChange={(e) => setPilihan({ ...pilihan, [namaFungsi]: { ...p, provider: e.target.value } })}
                    aria-label={`Provider untuk fungsi ${namaFungsi}`}
                  >
                    <option value="">— belum diatur —</option>
                    {daftar.map((x) => (
                      <option
                        key={x.id}
                        value={x.id}
                        disabled={x.bisa_chat === false && String(x.id) !== p.provider}
                      >
                        {x.nama}
                        {x.bisa_chat === false ? ' — belum bisa chat' : ''}
                      </option>
                    ))}
                  </select>
                  <PemilihModel
                    nilai={p.model}
                    onUbah={(m) => setPilihan({ ...pilihan, [namaFungsi]: { ...p, model: m } })}
                    pilihan={modelTerdeteksi[Number(p.provider)]?.model ?? []}
                    placeholder="Pilih atau ketik model…"
                    ariaLabel={`Model untuk fungsi ${namaFungsi}`}
                  />
                  <Tombol ukuran="sm" className="h-10" onClick={() => void simpanFungsi(namaFungsi)} disabled={sibuk}>
                    <Save /> Simpan
                  </Tombol>
                </div>
                {tidakBisaChat ? (
                  <p className="mt-1 text-xs text-amber-600 dark:text-amber-500" role="alert">
                    {saat?.peringatan ??
                      `Provider ${terpilih?.nama} belum bisa chat — fungsi ini akan gagal; pilih provider yang bisa chat.`}
                  </p>
                ) : null}
              </div>
            )
          })}
        </IsiKartu>
      </Kartu>

      {/* Satu dialog konfirmasi bersama untuk aksi dari menu ⋯ */}
      <Konfirmasi open={konfirmasi !== null} onOpenChange={(buka) => { if (!buka) setKonfirmasi(null) }}>
        {konfirmasi?.jenis === 'hapus' ? (
          <IsiKonfirmasi
            judul={`Hapus provider "${konfirmasi.provider.nama}" secara permanen?`}
            deskripsi={
              konfirmasi.provider.metode_auth === 'oauth'
                ? 'Provider beserta token OAuth tersimpan DIHAPUS PERMANEN dari server dan tidak bisa dikembalikan. Fungsi AI yang memakai provider ini berhenti. Untuk berhenti sementara, pakai Nonaktifkan.'
                : 'Provider beserta API key tersimpan DIHAPUS PERMANEN dari server dan tidak bisa dikembalikan. Fungsi AI yang memakai provider ini berhenti. Untuk berhenti sementara, pakai Nonaktifkan.'
            }
            labelLanjut="Hapus"
            onLanjut={jalankanKonfirmasi}
          />
        ) : konfirmasi?.jenis === 'nonaktif' ? (
          <IsiKonfirmasi
            judul={`Nonaktifkan provider "${konfirmasi.provider.nama}"?`}
            deskripsi="Provider tidak dipakai fungsi AI selama nonaktif. Token dan konfigurasi tetap tersimpan — aktifkan lagi kapan saja dari halaman ini."
            labelLanjut="Nonaktifkan"
            onLanjut={jalankanKonfirmasi}
          />
        ) : konfirmasi?.jenis === 'putuskan' ? (
          <IsiKonfirmasi
            judul={`Putuskan ${konfirmasi.provider.preset_label ?? konfirmasi.provider.nama}?`}
            deskripsi="Token OAuth tersimpan dihapus. Fungsi AI yang memakai provider ini berhenti sampai akun dihubungkan ulang."
            labelLanjut="Putuskan"
            onLanjut={jalankanKonfirmasi}
          />
        ) : null}
      </Konfirmasi>
    </div>
  )
}
