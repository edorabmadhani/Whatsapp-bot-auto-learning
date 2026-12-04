import { createFileRoute } from '@tanstack/react-router'
import { LayoutDashboard } from 'lucide-react'
import { KepalaHalaman } from '@/components/layout/kepala-halaman'
import { KeadaanKosong } from '@/components/ui/keadaan'
import { Kartu } from '@/components/ui/kartu'
import { useAuth } from '@/lib/auth'

function Dasbor() {
  const { pengguna } = useAuth()

  return (
    <>
      <KepalaHalaman
        judul={`Halo, ${pengguna?.nama.split(' ')[0] ?? 'Rekan'}`}
        deskripsi="Mulai bangun dasbor Anda di sini."
        remah={[{ label: 'Dasbor' }]}
      />

      <Kartu>
        <KeadaanKosong
          ikon={LayoutDashboard}
          judul="Dasbor masih kosong"
          deskripsi="Tambahkan KartuStatistik dan Bagan sesuai kebutuhan. Resepnya ada di docs/RESEP.md."
        />
      </Kartu>
    </>
  )
}

export const Route = createFileRoute('/_app/')({ component: Dasbor })
