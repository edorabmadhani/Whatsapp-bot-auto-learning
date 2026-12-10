import { useEffect, useState } from 'react'
import { toast } from 'sonner'
import { Lencana, type WarnaLencana } from '@/components/ui/lencana'
import { useAuth } from '@/lib/auth'
import { pesanRamah } from '@/lib/tipe'
import { type Daftar, type Usaha, minta } from '@/lib/ultiwa-api'

export function formatTanggal(epochDetik: number | null | undefined): string {
  if (!epochDetik) return '—'
  return new Date(epochDetik * 1000).toLocaleDateString('id-ID', {
    day: 'numeric',
    month: 'short',
    year: 'numeric',
  })
}

export function warnaStatusTenant(status: string): WarnaLencana {
  if (status === 'aktif') return 'success'
  if (status === 'trial') return 'info'
  if (status === 'tunggakan') return 'warning'
  if (status === 'ditangguhkan') return 'danger'
  return 'netral'
}

export function LencanaStatusTenant({ status }: { status: string }) {
  return (
    <Lencana warna={warnaStatusTenant(status)} ukuran="sm">
      {status}
    </Lencana>
  )
}

/** Toast galat yang manusiawi untuk 402/403/429 dan galat lain. */
export function tampilGalat(e: unknown, cadangan: string) {
  toast.error(e ? pesanRamah(e) : cadangan)
}

export interface PilihanUsaha {
  id: number
  nama: string
  peran?: string
}

/**
 * Pemilih usaha aktif dari membership pengguna; superadmin tanpa membership
 * jatuh ke daftar usaha dari API. Memanggil onUbah dengan usaha pertama
 * begitu daftar tersedia bila belum ada pilihan.
 */
export function PemilihUsaha({
  nilai,
  onUbah,
}: {
  nilai: number | null
  onUbah: (id: number) => void
}) {
  const { pengguna } = useAuth()
  const [daftar, setDaftar] = useState<PilihanUsaha[]>([])

  useEffect(() => {
    const dariMembership = (pengguna?.membership ?? []).map((m) => ({
      id: m.usaha_id,
      nama: m.nama_usaha,
      peran: m.peran,
    }))
    if (dariMembership.length > 0) {
      setDaftar(dariMembership)
      return
    }
    let batal = false
    minta<Daftar<Usaha>>('/api/usaha?per_halaman=100')
      .then((d) => {
        if (!batal) setDaftar(d.items.map((u) => ({ id: u.id, nama: u.nama })))
      })
      .catch(() => {})
    return () => {
      batal = true
    }
  }, [pengguna?.membership])

  useEffect(() => {
    if (nilai === null && daftar.length > 0) onUbah(daftar[0]!.id)
  }, [nilai, daftar, onUbah])

  if (daftar.length === 0) {
    return <p className="text-sm text-muted-foreground">Belum ada usaha. Buat usaha dulu di menu Usaha.</p>
  }
  return (
    <label className="flex items-center gap-2 text-sm">
      <span className="font-medium">Usaha</span>
      <select
        aria-label="Pilih usaha"
        className="rounded-md border bg-background px-3 py-2"
        value={nilai ?? ''}
        onChange={(e) => onUbah(Number(e.target.value))}
      >
        {daftar.map((u) => (
          <option key={u.id} value={u.id}>
            {u.nama}
            {u.peran ? ` (${u.peran})` : ''}
          </option>
        ))}
      </select>
    </label>
  )
}
