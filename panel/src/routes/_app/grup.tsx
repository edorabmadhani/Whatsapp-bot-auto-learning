import { createFileRoute } from '@tanstack/react-router'
import { Eye, RefreshCw, Save, Users } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KeadaanKosong } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Sakelar } from '@/components/ui/kendali'
import { AreaTeks, Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import { type Daftar, type Grup, type Nomor, type PesanGrup, type Usaha, formatWaktu, minta } from '@/lib/ultiwa-api'

export const Route = createFileRoute('/_app/grup')({
  component: HalamanGrup,
})

interface DrafGrup {
  usaha_id: number | null
  jam_terbit: string
  template_report: string
  gaya_bahasa: string
}

function HalamanGrup() {
  const [grups, setGrups] = useState<Grup[]>([])
  const [nomors, setNomors] = useState<Nomor[]>([])
  const [usahas, setUsahas] = useState<Usaha[]>([])
  const [nomorId, setNomorId] = useState<number | null>(null)
  const [draf, setDraf] = useState<Record<number, DrafGrup>>({})
  const [pesanGrup, setPesanGrup] = useState<Record<number, PesanGrup[]>>({})
  const [sibuk, setSibuk] = useState(false)

  const muat = useCallback(async () => {
    try {
      const [g, n, u] = await Promise.all([
        minta<Daftar<Grup>>('/api/grup?per_halaman=100'),
        minta<Daftar<Nomor>>('/api/nomor?per_halaman=100'),
        minta<Daftar<Usaha>>('/api/usaha?per_halaman=100'),
      ])
      setGrups(g.items)
      setNomors(n.items.filter((x) => x.jalur === 'unofficial'))
      setUsahas(u.items)
      setNomorId((lama) => lama ?? n.items.find((x) => x.jalur === 'unofficial')?.id ?? null)
      setDraf((lama) => {
        const baru = { ...lama }
        for (const grup of g.items) {
          baru[grup.id] ??= {
            usaha_id: grup.usaha_id,
            jam_terbit: grup.jam_terbit ?? '',
            template_report: grup.template_report ?? '',
            gaya_bahasa: grup.gaya_bahasa ?? '',
          }
        }
        return baru
      })
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Data grup tidak bisa dimuat')
    }
  }, [])

  useEffect(() => {
    void muat()
  }, [muat])

  async function sinkron() {
    if (!nomorId) return
    setSibuk(true)
    try {
      const hasil = await minta<{ disinkronkan: number }>('/api/grup/sinkron', {
        method: 'POST',
        body: JSON.stringify({ nomor_id: nomorId }),
      })
      toast.success(`${hasil.disinkronkan} grup disinkronkan dari gateway.`)
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Sinkron grup gagal')
    } finally {
      setSibuk(false)
    }
  }

  async function ubah(grup: Grup, badan: Record<string, unknown>) {
    try {
      const segar = await minta<Grup>(`/api/grup/${grup.id}`, {
        method: 'PATCH',
        body: JSON.stringify(badan),
      })
      setGrups((semua) => semua.map((g) => (g.id === grup.id ? { ...g, ...segar } : g)))
      return segar
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Grup gagal disimpan')
      return null
    }
  }

  async function simpanDraf(grup: Grup) {
    const d = draf[grup.id]
    if (!d) return
    setSibuk(true)
    try {
      const badan: Record<string, unknown> = {
        jam_terbit: d.jam_terbit.trim() || '',
        template_report: d.template_report,
        gaya_bahasa: d.gaya_bahasa,
      }
      if (d.usaha_id === null || d.usaha_id === undefined)
        badan.lepas_usaha = grup.usaha_id !== null && grup.usaha_id !== undefined
      else badan.usaha_id = d.usaha_id
      if (await ubah(grup, badan)) toast.success(`Pengaturan grup "${grup.nama}" disimpan.`)
    } finally {
      setSibuk(false)
    }
  }

  async function lihatPesan(grup: Grup) {
    try {
      const d = await minta<Daftar<PesanGrup>>(`/api/grup/${grup.id}/pesan?per_halaman=50`)
      setPesanGrup((lama) => ({ ...lama, [grup.id]: d.items }))
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Pesan grup tidak bisa dimuat')
    }
  }

  return (
    <div className="space-y-6">
      <Kartu>
        <KepalaKartu>
          <JudulKartu>
            <Users className="mr-2 inline h-5 w-5" /> Grup WhatsApp
          </JudulKartu>
          <DeskripsiKartu>
            Grup hanya ada di nomor unofficial. Sinkronkan daftar grup dari gateway, lalu nyalakan rekaman per grup —
            pesan grup hanya tersimpan untuk grup yang direkam. Report harian dibuat dari pesan tersimpan dan selalu
            berstatus draf sampai disetujui di halaman Report.
          </DeskripsiKartu>
        </KepalaKartu>
        <IsiKartu>
          <div className="flex flex-wrap items-end gap-3">
            <label className="space-y-1">
              <span className="text-sm font-medium">Nomor unofficial</span>
              <select
                className="block rounded-md border bg-background px-3 py-2"
                value={nomorId ?? ''}
                onChange={(e) => setNomorId(Number(e.target.value))}
              >
                {nomors.length === 0 && <option value="">Belum ada nomor unofficial</option>}
                {nomors.map((n) => (
                  <option key={n.id} value={n.id}>
                    {n.nomor} ({n.status})
                  </option>
                ))}
              </select>
            </label>
            <Tombol onClick={() => void sinkron()} disabled={sibuk || !nomorId}>
              <RefreshCw className="mr-2 h-4 w-4" /> Sinkron Grup
            </Tombol>
          </div>
        </IsiKartu>
      </Kartu>

      {grups.length === 0 ? (
        <Kartu>
          <IsiKartu>
            <KeadaanKosong
              judul="Belum ada grup tersinkron"
              deskripsi="Pilih nomor unofficial yang terhubung, lalu klik Sinkron Grup. Grup yang muncul tetap tidak direkam sampai sakelarnya dinyalakan."
            />
          </IsiKartu>
        </Kartu>
      ) : (
        grups.map((grup) => {
          const d = draf[grup.id]
          const pesan = pesanGrup[grup.id]
          return (
            <Kartu key={grup.id}>
              <KepalaKartu>
                <JudulKartu>{grup.nama}</JudulKartu>
                <DeskripsiKartu>
                  {grup.jid} · nomor {grup.nomor ?? '—'} · {grup.jumlah_pesan} pesan tersimpan
                </DeskripsiKartu>
              </KepalaKartu>
              <IsiKartu className="space-y-4">
                <div className="flex flex-wrap items-center gap-6">
                  <label className="flex items-center gap-2 text-sm">
                    <Sakelar
                      checked={grup.direkam}
                      onCheckedChange={(v) => void ubah(grup, { direkam: v })}
                    />
                    Rekam pesan grup ini
                  </label>
                  <label className="space-y-1">
                    <span className="text-sm font-medium">Usaha</span>
                    <select
                      className="block rounded-md border bg-background px-3 py-2"
                      value={d?.usaha_id ?? ''}
                      onChange={(e) =>
                        setDraf((lama) => ({
                          ...lama,
                          [grup.id]: { ...lama[grup.id]!, usaha_id: e.target.value ? Number(e.target.value) : null },
                        }))
                      }
                    >
                      <option value="">— belum ditempel —</option>
                      {usahas.map((u) => (
                        <option key={u.id} value={u.id}>
                          {u.nama}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label className="space-y-1">
                    <span className="text-sm font-medium">Jam terbit report (WIB)</span>
                    <Masukan
                      type="time"
                      value={d?.jam_terbit ?? ''}
                      onChange={(e) =>
                        setDraf((lama) => ({ ...lama, [grup.id]: { ...lama[grup.id]!, jam_terbit: e.target.value } }))
                      }
                      className="w-36"
                    />
                  </label>
                  <label className="flex-1 space-y-1">
                    <span className="text-sm font-medium">Gaya bahasa report (opsional)</span>
                    <Masukan
                      value={d?.gaya_bahasa ?? ''}
                      onChange={(e) =>
                        setDraf((lama) => ({ ...lama, [grup.id]: { ...lama[grup.id]!, gaya_bahasa: e.target.value } }))
                      }
                      placeholder="mis. santai dan hangat"
                    />
                  </label>
                </div>
                <label className="block space-y-1">
                  <span className="text-sm font-medium">Template report (opsional)</span>
                  <AreaTeks
                    rows={5}
                    value={d?.template_report ?? ''}
                    onChange={(e) =>
                      setDraf((lama) => ({ ...lama, [grup.id]: { ...lama[grup.id]!, template_report: e.target.value } }))
                    }
                    placeholder={'Kosongkan untuk template bawaan. Placeholder: {{nama_grup}}, {{tanggal}}, {{jumlah_pesan}}, {{jumlah_pengirim}}, {{ringkasan}}'}
                  />
                </label>
                <div className="flex flex-wrap gap-2">
                  <Tombol ukuran="sm" onClick={() => void simpanDraf(grup)} disabled={sibuk}>
                    <Save className="mr-1 h-4 w-4" /> Simpan Pengaturan Grup
                  </Tombol>
                  <Tombol ukuran="sm" varian="garis" onClick={() => void lihatPesan(grup)}>
                    <Eye className="mr-1 h-4 w-4" /> Lihat Pesan Tersimpan
                  </Tombol>
                </div>
                {pesan && (
                  <div className="space-y-1 rounded-lg border p-3">
                    {pesan.length === 0 ? (
                      <p className="text-sm text-muted-foreground">Belum ada pesan tersimpan untuk grup ini.</p>
                    ) : (
                      pesan.map((p) => (
                        <p key={p.id} className="text-sm">
                          <span className="text-muted-foreground">{formatWaktu(p.waktu)} · </span>
                          <strong>{p.nama_pengirim ?? p.pengirim}:</strong> {p.isi ?? '(media)'}
                        </p>
                      ))
                    )}
                  </div>
                )}
              </IsiKartu>
            </Kartu>
          )
        })
      )}
    </div>
  )
}
