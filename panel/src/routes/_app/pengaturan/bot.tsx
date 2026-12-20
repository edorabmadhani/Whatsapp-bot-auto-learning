import { createFileRoute } from '@tanstack/react-router'
import { KeyRound, Save, Trash2 } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KolomForm } from '@/components/form/kolom'
import {
  DeskripsiKartu,
  IsiKartu,
  JudulKartu,
  Kartu,
  KakiKartu,
  KepalaKartu,
} from '@/components/ui/kartu'
import { IsiKonfirmasi, Konfirmasi, PemicuKonfirmasi } from '@/components/ui/keadaan'
import { Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'

export const Route = createFileRoute('/_app/pengaturan/bot')({
  component: PengaturanBot,
})

type ModeJalur = 'cloud' | 'baileys' | 'campuran'
type ModeUsaha = 'satu' | 'multi'

interface Setelan {
  mode_jalur: ModeJalur
  mode_usaha: ModeUsaha
  nomor_pemilik: string | null
  autoreply_kata_handoff: string[]
  autoreply_jeda_detik: number
}

interface KoneksiKirim {
  id: number
  nomor: string
  api_key: string
  cakupan: string[]
  webhook_secret: string
}

function tokenXsrf(): string | null {
  const cocok = document.cookie.match(/(?:^|; )XSRF-TOKEN=([^;]*)/)
  return cocok ? decodeURIComponent(cocok[1]!) : null
}

async function minta<T>(jalur: string, opsi: RequestInit = {}): Promise<T> {
  const metode = (opsi.method ?? 'GET').toUpperCase()
  const xsrf = metode === 'GET' ? null : tokenXsrf()
  const resp = await fetch(`${window.location.origin}${jalur}`, {
    ...opsi,
    credentials: 'include',
    headers: {
      Accept: 'application/json',
      ...(opsi.body ? { 'Content-Type': 'application/json' } : {}),
      ...(xsrf ? { 'X-XSRF-TOKEN': xsrf } : {}),
      ...opsi.headers,
    },
  })
  if (resp.status === 204) return undefined as T
  const isi = (await resp.json()) as { success: boolean; data: T; message: string | null }
  if (!resp.ok || !isi.success) {
    throw new Error(isi.message ?? `Gagal (${resp.status})`)
  }
  return isi.data
}

const OPSI_JALUR: { nilai: ModeJalur; label: string; ket: string }[] = [
  { nilai: 'cloud', label: 'Cloud API saja', ket: 'Hanya nomor official lewat Kirim' },
  { nilai: 'baileys', label: 'Baileys saja', ket: 'Hanya nomor unofficial lewat gateway' },
  { nilai: 'campuran', label: 'Campuran', ket: 'Kedua jalur aktif, tiap nomor punya jalurnya' },
]

const OPSI_USAHA: { nilai: ModeUsaha; label: string }[] = [
  { nilai: 'satu', label: 'Satu usaha' },
  { nilai: 'multi', label: 'Multi usaha' },
]

function PengaturanBot() {
  const [setelan, setSetelan] = useState<Setelan | null>(null)
  const [koneksi, setKoneksi] = useState<KoneksiKirim[]>([])
  const [kunciBaru, setKunciBaru] = useState('')
  const [rahasiaWebhook, setRahasiaWebhook] = useState<Record<number, string>>({})
  const [sibuk, setSibuk] = useState(false)

  const muat = useCallback(async () => {
    try {
      const [s, k] = await Promise.all([
        minta<Setelan>('/api/pengaturan'),
        minta<KoneksiKirim[]>('/api/kirim'),
      ])
      setSetelan(s)
      setKoneksi(k)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Pengaturan tidak bisa dimuat')
    }
  }, [])

  useEffect(() => {
    void muat()
  }, [muat])

  async function simpan(patch: Partial<Setelan>) {
    setSibuk(true)
    try {
      const hasil = await minta<Setelan>('/api/pengaturan', {
        method: 'PATCH',
        body: JSON.stringify(patch),
      })
      setSetelan(hasil)
      toast.success('Pengaturan WaBotLearning tersimpan.')
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menyimpan')
    } finally {
      setSibuk(false)
    }
  }

  async function tambahKirim() {
    if (!kunciBaru.trim()) return
    setSibuk(true)
    try {
      await minta('/api/kirim', { method: 'POST', body: JSON.stringify({ api_key: kunciBaru.trim() }) })
      setKunciBaru('')
      toast.success('Koneksi Kirim tersimpan.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menyimpan koneksi Kirim')
    } finally {
      setSibuk(false)
    }
  }

  async function simpanRahasiaWebhook(id: number) {
    const rahasia = rahasiaWebhook[id]?.trim()
    if (!rahasia) return
    setSibuk(true)
    try {
      await minta(`/api/kirim/${id}`, { method: 'PATCH', body: JSON.stringify({ webhook_secret: rahasia }) })
      setRahasiaWebhook((r) => ({ ...r, [id]: '' }))
      toast.success('Rahasia webhook Kirim tersimpan.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menyimpan rahasia webhook')
    } finally {
      setSibuk(false)
    }
  }

  async function hapusKirim(id: number) {
    setSibuk(true)
    try {
      await minta(`/api/kirim/${id}`, { method: 'DELETE' })
      toast.success('Koneksi Kirim dihapus.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menghapus')
    } finally {
      setSibuk(false)
    }
  }

  if (!setelan) {
    return (
      <Kartu>
        <IsiKartu>Memuat pengaturan…</IsiKartu>
      </Kartu>
    )
  }

  return (
    <div className="space-y-4">
      <Kartu>
        <KepalaKartu>
          <div>
            <JudulKartu>Mode jalur</JudulKartu>
            <DeskripsiKartu>Cara WaBotLearning tersambung ke WhatsApp</DeskripsiKartu>
          </div>
        </KepalaKartu>
        <IsiKartu className="space-y-2">
          {OPSI_JALUR.map((o) => (
            <label key={o.nilai} className="flex cursor-pointer items-start gap-3 rounded-control border p-3">
              <input
                type="radio"
                name="mode_jalur"
                className="mt-1"
                checked={setelan.mode_jalur === o.nilai}
                onChange={() => void simpan({ mode_jalur: o.nilai })}
              />
              <span>
                <span className="block text-sm font-semibold">{o.label}</span>
                <span className="block text-xs text-muted-foreground">{o.ket}</span>
              </span>
            </label>
          ))}
        </IsiKartu>
      </Kartu>

      <Kartu>
        <KepalaKartu>
          <div>
            <JudulKartu>Mode usaha &amp; nomor pemilik</JudulKartu>
            <DeskripsiKartu>Nomor pemilik adalah tujuan draf report dan notifikasi handoff</DeskripsiKartu>
          </div>
        </KepalaKartu>
        <IsiKartu className="space-y-4">
          <div className="flex flex-wrap gap-2">
            {OPSI_USAHA.map((o) => (
              <label key={o.nilai} className="flex cursor-pointer items-center gap-2 rounded-control border px-3 py-2">
                <input
                  type="radio"
                  name="mode_usaha"
                  checked={setelan.mode_usaha === o.nilai}
                  onChange={() => void simpan({ mode_usaha: o.nilai })}
                />
                <span className="text-sm font-medium">{o.label}</span>
              </label>
            ))}
          </div>
          <form
            className="flex flex-wrap items-end gap-3"
            onSubmit={(e) => {
              e.preventDefault()
              const nilai = new FormData(e.currentTarget).get('nomor_pemilik')
              void simpan({ nomor_pemilik: String(nilai ?? '') })
            }}
          >
            <KolomForm id="wabotlearning-nomor" label="Nomor WA pemilik (format 62…)">
              <Masukan
                id="wabotlearning-nomor"
                name="nomor_pemilik"
                inputMode="tel"
                placeholder="6281234567890"
                defaultValue={setelan.nomor_pemilik ?? ''}
              />
            </KolomForm>
            <Tombol type="submit" disabled={sibuk}>
              <Save /> Simpan nomor
            </Tombol>
          </form>
          <form
            className="space-y-3 border-t pt-4"
            onSubmit={(e) => {
              e.preventDefault()
              const fd = new FormData(e.currentTarget)
              const kata = String(fd.get('autoreply_kata_handoff') ?? '')
                .split(',')
                .map((k) => k.trim())
                .filter(Boolean)
              void simpan({
                autoreply_kata_handoff: kata,
                autoreply_jeda_detik: Number(fd.get('autoreply_jeda_detik') ?? 20),
              })
            }}
          >
            <KolomForm id="wabotlearning-1" label="Kata handoff / sensitif (pisahkan koma)">
              <Masukan
                name="autoreply_kata_handoff"
                defaultValue={(setelan.autoreply_kata_handoff ?? []).join(', ')}
                placeholder="admin, manusia, cs, orang, diskon, nego"
              />
            </KolomForm>
            <KolomForm id="wabotlearning-2" label="Jeda auto-reply per chat (detik)">
              <Masukan name="autoreply_jeda_detik" type="number" min={0} defaultValue={setelan.autoreply_jeda_detik ?? 20} />
            </KolomForm>
            <Tombol type="submit" disabled={sibuk}>
              <Save /> Simpan auto-reply
            </Tombol>
          </form>
        </IsiKartu>
        <KakiKartu>
          <span className="text-xs text-muted-foreground">Perubahan mode langsung tersimpan saat dipilih.</span>
        </KakiKartu>
      </Kartu>

      {setelan.mode_jalur !== 'baileys' && (
        <Kartu>
          <KepalaKartu>
            <div>
              <JudulKartu>Koneksi Kirim (nomor official)</JudulKartu>
              <DeskripsiKartu>
                Satu API key mewakili satu workspace Kirim; semua nomor di workspace itu terdeteksi otomatis. Key dan
                rahasia webhook disimpan terenkripsi dan hanya tampil tersamar.
              </DeskripsiKartu>
            </div>
          </KepalaKartu>
          <IsiKartu className="space-y-4">
            {koneksi.length === 0 ? (
              <p className="text-sm text-muted-foreground">Belum ada koneksi Kirim.</p>
            ) : (
              <ul className="divide-y">
                {koneksi.map((k) => (
                  <li key={k.id} className="flex flex-wrap items-center justify-between gap-3 py-3">
                    <div className="space-y-2">
                      <p className="text-sm font-semibold">{k.nomor}</p>
                      <p className="text-xs text-muted-foreground">
                        <KeyRound className="mr-1 inline size-3" />
                        {k.api_key}
                        {k.cakupan.length > 0 ? ` · ${k.cakupan.join(', ')}` : ''}
                        {` · rahasia webhook ${k.webhook_secret}`}
                      </p>
                      <p className="text-xs text-muted-foreground">
                        URL webhook untuk Kirim (Developer → Webhook):{' '}
                        <code className="font-mono">{`${window.location.origin}/webhook/kirim`}</code>
                      </p>
                      <form
                        className="flex flex-wrap items-end gap-2"
                        onSubmit={(e) => {
                          e.preventDefault()
                          void simpanRahasiaWebhook(k.id)
                        }}
                      >
                        <KolomForm id={`wabotlearning-kirim-webhook-${k.id}`} label="Rahasia webhook dari Kirim">
                          <Masukan
                            id={`wabotlearning-kirim-webhook-${k.id}`}
                            type="password"
                            autoComplete="off"
                            placeholder="Tempel rahasia yang tampil sekali di Kirim"
                            value={rahasiaWebhook[k.id] ?? ''}
                            onChange={(e) => setRahasiaWebhook((r) => ({ ...r, [k.id]: e.target.value }))}
                          />
                        </KolomForm>
                        <Tombol type="submit" varian="garis" disabled={sibuk || !rahasiaWebhook[k.id]?.trim()}>
                          Simpan rahasia
                        </Tombol>
                      </form>
                    </div>
                    <Konfirmasi>
                      <PemicuKonfirmasi asChild>
                        <Tombol type="button" varian="bahaya" disabled={sibuk}>
                          <Trash2 /> Hapus
                        </Tombol>
                      </PemicuKonfirmasi>
                      <IsiKonfirmasi
                        judul={`Hapus koneksi Kirim ${k.nomor}?`}
                        deskripsi="Nomor official yang memakai koneksi ini berhenti menerima dan mengirim pesan sampai koneksi baru ditambahkan."
                        labelLanjut="Hapus"
                        onLanjut={() => void hapusKirim(k.id)}
                      />
                    </Konfirmasi>
                  </li>
                ))}
              </ul>
            )}
            <form
              className="flex flex-wrap items-end gap-3"
              onSubmit={(e) => {
                e.preventDefault()
                void tambahKirim()
              }}
            >
              <KolomForm id="wabotlearning-kirim-key" label="API key Kirim baru">
                <Masukan
                  id="wabotlearning-kirim-key"
                  type="password"
                  autoComplete="off"
                  placeholder="Tempel API key dari kirim.example.com"
                  value={kunciBaru}
                  onChange={(e) => setKunciBaru(e.target.value)}
                />
              </KolomForm>
              <Tombol type="submit" disabled={sibuk || !kunciBaru.trim()}>
                <KeyRound /> Tambah koneksi
              </Tombol>
            </form>
          </IsiKartu>
        </Kartu>
      )}
    </div>
  )
}