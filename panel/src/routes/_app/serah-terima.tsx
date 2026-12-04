import { createFileRoute } from '@tanstack/react-router'
import { Handshake } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KeadaanKosong } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { type Daftar, type SerahTerima, formatWaktu, minta } from '@/lib/ultiwa-api'

export const Route = createFileRoute('/_app/serah-terima')({
  component: HalamanSerahTerima,
})

function HalamanSerahTerima() {
  const [daftar, setDaftar] = useState<SerahTerima[]>([])

  const muat = useCallback(async () => {
    try {
      const d = await minta<Daftar<SerahTerima>>('/api/serah-terima?per_halaman=100')
      setDaftar(d.items)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Serah terima tidak bisa dimuat')
    }
  }, [])

  useEffect(() => {
    void muat()
  }, [muat])

  return (
    <Kartu>
      <KepalaKartu>
        <JudulKartu>
          <Handshake className="mr-2 inline h-5 w-5" /> Serah Terima (Handoff)
        </JudulKartu>
        <DeskripsiKartu>Chat yang dijeda bot karena pelanggan meminta manusia atau memakai kata sensitif. Bot tetap jeda sampai dilanjutkan dari halaman Percakapan.</DeskripsiKartu>
      </KepalaKartu>
      <IsiKartu className="space-y-2">
        {daftar.length === 0 ? (
          <KeadaanKosong judul="Tidak ada handoff" deskripsi="Belum ada chat yang diserahkan ke manusia." />
        ) : (
          daftar.map((s) => (
            <div key={s.id} className="rounded-lg border p-3 text-sm">
              <span className="font-medium">{s.kontak}</span> · percakapan #{s.percakapan_id} · {formatWaktu(s.waktu)}
              <div className="text-muted-foreground">
                {s.alasan}
                {s.kata_pemicu ? ` · kata: ${s.kata_pemicu}` : ''} · pemilik diberitahu: {s.diberitahu_pada ? formatWaktu(s.diberitahu_pada) : 'belum'}
              </div>
            </div>
          ))
        )}
      </IsiKartu>
    </Kartu>
  )
}
