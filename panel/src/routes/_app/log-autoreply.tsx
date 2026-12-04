import { createFileRoute } from '@tanstack/react-router'
import { ScrollText } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KeadaanKosong } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { type Daftar, type LogAutoreply, formatWaktu, minta } from '@/lib/ultiwa-api'

export const Route = createFileRoute('/_app/log-autoreply')({
  component: HalamanLogAutoreply,
})

function HalamanLogAutoreply() {
  const [log, setLog] = useState<LogAutoreply[]>([])
  const [filter, setFilter] = useState('')

  const muat = useCallback(async () => {
    try {
      const q = filter ? `&keputusan=${filter}` : ''
      const d = await minta<Daftar<LogAutoreply>>(`/api/log-autoreply?per_halaman=100${q}`)
      setLog(d.items)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Log tidak bisa dimuat')
    }
  }, [filter])

  useEffect(() => {
    void muat()
  }, [muat])

  return (
    <Kartu>
      <KepalaKartu>
        <JudulKartu>
          <ScrollText className="mr-2 inline h-5 w-5" /> Log Auto-reply
        </JudulKartu>
        <DeskripsiKartu>Setiap keputusan mesin auto-reply: handoff, bank, AI, atau dilewati beserta alasannya.</DeskripsiKartu>
      </KepalaKartu>
      <IsiKartu className="space-y-4">
        <select className="rounded-md border bg-background px-3 py-2" value={filter} onChange={(e) => setFilter(e.target.value)}>
          <option value="">Semua keputusan</option>
          <option value="handoff">handoff</option>
          <option value="bank">bank</option>
          <option value="ai">ai</option>
          <option value="lewat">lewat</option>
        </select>
        {log.length === 0 ? (
          <KeadaanKosong judul="Belum ada log" deskripsi="Log muncul setelah ada pesan masuk yang diproses." />
        ) : (
          <div className="space-y-2">
            {log.map((l) => (
              <div key={l.id} className="rounded-lg border p-3 text-sm">
                <span className="font-medium">{l.keputusan}</span> · percakapan #{l.percakapan_id} · {formatWaktu(l.waktu)}
                {l.skor_bank !== null && l.skor_bank !== undefined && (
                  <> · skor bank {l.skor_bank.toFixed(2)}</>
                )}
                <div className="text-muted-foreground">{l.alasan}</div>
              </div>
            ))}
          </div>
        )}
      </IsiKartu>
    </Kartu>
  )
}
