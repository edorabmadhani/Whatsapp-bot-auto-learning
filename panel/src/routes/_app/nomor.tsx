import { createFileRoute } from '@tanstack/react-router'
import { Phone, Save } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KolomForm } from '@/components/form/kolom'
import { KeadaanKosong } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { PilihanRingkas, Sakelar } from '@/components/ui/kendali'
import { Lencana } from '@/components/ui/lencana'
import { Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import { type Daftar, type Nomor, type SetelanUltiwa, type Usaha, minta } from '@/lib/ultiwa-api'

export const Route = createFileRoute('/_app/nomor')({
  component: HalamanNomor,
})

function BarisNomor({
  n,
  usaha,
  modeMulti,
  sibuk,
  onUbah,
}: {
  n: Nomor
  usaha: Usaha[]
  modeMulti: boolean
  sibuk: boolean
  onUbah: (id: number, patch: Partial<Nomor>) => Promise<void>
}) {
  const [label, setLabel] = useState(n.label ?? '')
  return (
    <li className="space-y-3 py-4">
      <div className="flex flex-wrap items-center gap-2">
        <p className="text-sm font-semibold">{n.nomor}</p>
        <Lencana warna={n.jalur === 'official' ? 'success' : 'warning'}>
          {n.jalur === 'official' ? 'Official (Kirim)' : 'Unofficial (Baileys)'}
        </Lencana>
        <Lencana warna={n.status === 'terhubung' ? 'primary' : 'danger'}>{n.status}</Lencana>
        {n.dipakai_sistem_lama ? <Lencana warna="warning">Masih dipakai sistem lama</Lencana> : null}
      </div>
      <div className="flex flex-wrap items-end gap-4">
        {modeMulti ? (
          <KolomForm id={`nomor-usaha-${n.id}`} label="Usaha">
            <PilihanRingkas
              id={`nomor-usaha-${n.id}`}
              nilai={n.usaha_id ? String(n.usaha_id) : undefined}
              placeholder="Belum ditempel"
              opsi={usaha.map((u) => ({ nilai: String(u.id), label: u.nama }))}
              onUbah={(v) => void onUbah(n.id, { usaha_id: Number(v) })}
            />
          </KolomForm>
        ) : (
          <p className="text-xs text-muted-foreground">Usaha: {n.usaha_nama ?? 'Utama'}</p>
        )}
        <form
          className="flex items-end gap-2"
          onSubmit={(e) => {
            e.preventDefault()
            void onUbah(n.id, { label })
          }}
        >
          <KolomForm id={`nomor-label-${n.id}`} label="Label">
            <Masukan
              id={`nomor-label-${n.id}`}
              placeholder="mis. CS Utama"
              value={label}
              onChange={(e) => setLabel(e.target.value)}
            />
          </KolomForm>
          <Tombol type="submit" varian="garis" ukuran="sm" disabled={sibuk}>
            <Save /> Simpan
          </Tombol>
        </form>
        <label className="flex items-center gap-2 pb-1 text-sm">
          <Sakelar
            checked={n.dipakai_sistem_lama}
            onCheckedChange={(v) => void onUbah(n.id, { dipakai_sistem_lama: v })}
          />
          Dipakai sistem lama
        </label>
      </div>
    </li>
  )
}

function HalamanNomor() {
  const [setelan, setSetelan] = useState<SetelanUltiwa | null>(null)
  const [daftar, setDaftar] = useState<Nomor[]>([])
  const [usaha, setUsaha] = useState<Usaha[]>([])
  const [sibuk, setSibuk] = useState(false)

  const muat = useCallback(async () => {
    try {
      const [s, n, u] = await Promise.all([
        minta<SetelanUltiwa>('/api/pengaturan'),
        minta<Daftar<Nomor>>('/api/nomor?per_halaman=100'),
        minta<Daftar<Usaha>>('/api/usaha?per_halaman=100'),
      ])
      setSetelan(s)
      setDaftar(n.items)
      setUsaha(u.items)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Nomor tidak bisa dimuat')
    }
  }, [])

  useEffect(() => {
    void muat()
  }, [muat])

  async function ubah(id: number, patch: Partial<Nomor>) {
    setSibuk(true)
    try {
      await minta(`/api/nomor/${id}`, { method: 'PATCH', body: JSON.stringify(patch) })
      toast.success('Nomor diperbarui.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal memperbarui nomor')
    } finally {
      setSibuk(false)
    }
  }

  if (!setelan) {
    return (
      <Kartu>
        <IsiKartu>Memuat nomor…</IsiKartu>
      </Kartu>
    )
  }

  const official = daftar.filter((n) => n.jalur === 'official')
  const unofficial = daftar.filter((n) => n.jalur === 'unofficial')

  return (
    <div className="space-y-4">
      <Kartu>
        <KepalaKartu>
          <div>
            <JudulKartu>Nomor official (Kirim)</JudulKartu>
            <DeskripsiKartu>
              Muncul otomatis dari koneksi Kirim di Pengaturan. Tempelkan ke usaha dan beri label di sini.
            </DeskripsiKartu>
          </div>
        </KepalaKartu>
        <IsiKartu>
          {official.length === 0 ? (
            <KeadaanKosong
              judul="Belum ada nomor official"
              deskripsi="Tambahkan API key Kirim di Pengaturan ULTIWA — nomornya akan muncul di sini."
              ikon={Phone}
            />
          ) : (
            <ul className="divide-y">
              {official.map((n) => (
                <BarisNomor key={n.id} n={n} usaha={usaha} modeMulti={setelan.mode_usaha === 'multi'} sibuk={sibuk} onUbah={ubah} />
              ))}
            </ul>
          )}
        </IsiKartu>
      </Kartu>

      {setelan.mode_jalur !== 'cloud' ? (
        <Kartu>
          <KepalaKartu>
            <div>
              <JudulKartu>Nomor unofficial (Baileys)</JudulKartu>
              <DeskripsiKartu>Ditautkan lewat QR atau kode pairing dari gateway ULTIWA.</DeskripsiKartu>
            </div>
          </KepalaKartu>
          <IsiKartu>
            {unofficial.length === 0 ? (
              <KeadaanKosong
                judul="Gateway Baileys belum tersedia"
                deskripsi="Penautan nomor unofficial menyusul di Rencana 3. Mode jalur saat ini tetap bisa memakai nomor official."
                ikon={Phone}
              />
            ) : (
              <ul className="divide-y">
                {unofficial.map((n) => (
                  <BarisNomor key={n.id} n={n} usaha={usaha} modeMulti={setelan.mode_usaha === 'multi'} sibuk={sibuk} onUbah={ubah} />
                ))}
              </ul>
            )}
          </IsiKartu>
        </Kartu>
      ) : null}
    </div>
  )
}
