import { createFileRoute, Link } from '@tanstack/react-router'
import { ArrowRight, Bot, Handshake, Inbox, MessagesSquare } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KepalaHalaman } from '@/components/layout/kepala-halaman'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Lencana } from '@/components/ui/lencana'
import { type RingkasanData, formatWaktu, minta } from '@/lib/wabot-api'
import { useAuth } from '@/lib/auth'

export const Route = createFileRoute('/_app/')({
  component: Ringkasan,
})

function KartuAngka({ judul, nilai, ikon: Ikon }: { judul: string; nilai: number; ikon: typeof Inbox }) {
  return (
    <Kartu>
      <IsiKartu className="flex items-center gap-3">
        <span className="rounded-control bg-primary/10 p-2 text-primary">
          <Ikon className="size-5" />
        </span>
        <span>
          <span className="block text-2xl font-bold">{nilai}</span>
          <span className="block text-sm text-muted-foreground">{judul}</span>
        </span>
      </IsiKartu>
    </Kartu>
  )
}

function Ringkasan() {
  const { pengguna } = useAuth()
  const [data, setData] = useState<RingkasanData | null>(null)

  const muat = useCallback(async () => {
    try {
      setData(await minta<RingkasanData>('/api/ringkasan'))
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Ringkasan tidak bisa dimuat')
    }
  }, [])

  useEffect(() => {
    void muat()
  }, [muat])

  return (
    <>
      <KepalaHalaman
        judul={`Ringkasan${pengguna ? ` — Halo, ${pengguna.nama.split(' ')[0]}` : ''}`}
        deskripsi="Hitungan hari ini (WIB), status semua nomor, dan report grup yang menunggu persetujuan."
        remah={[{ label: 'Ringkasan' }]}
      />

      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <KartuAngka judul="Pesan masuk hari ini" nilai={data?.hari_ini.pesan_masuk ?? 0} ikon={Inbox} />
        <KartuAngka judul="Dijawab bank jawaban" nilai={data?.hari_ini.dijawab_bank ?? 0} ikon={MessagesSquare} />
        <KartuAngka judul="Dijawab AI" nilai={data?.hari_ini.dijawab_ai ?? 0} ikon={Bot} />
        <KartuAngka judul="Handoff ke manusia" nilai={data?.hari_ini.handoff ?? 0} ikon={Handshake} />
      </div>

      <div className="mt-4 grid gap-4 lg:grid-cols-2">
        <Kartu>
          <KepalaKartu>
            <div>
              <JudulKartu>Status Nomor</JudulKartu>
              <DeskripsiKartu>Semua nomor WhatsApp di WaBotLearning</DeskripsiKartu>
            </div>
          </KepalaKartu>
          <IsiKartu className="space-y-2">
            {(data?.nomor ?? []).length === 0 && (
              <p className="text-sm text-muted-foreground">Belum ada nomor. Tambahkan dari menu Nomor.</p>
            )}
            {(data?.nomor ?? []).map((n) => (
              <div key={n.id} className="flex items-center justify-between gap-3 rounded-control border px-3 py-2">
                <span className="min-w-0">
                  <span className="block truncate font-medium">{n.label ?? n.nomor}</span>
                  <span className="block text-xs text-muted-foreground">
                    {n.nomor} · {n.jalur === 'official' ? 'Resmi (Kirim)' : 'Tidak resmi (Baileys)'}
                  </span>
                </span>
                <Lencana warna={n.status === 'connected' || n.status === 'terhubung' ? 'success' : 'warning'}>
                  {n.status}
                </Lencana>
              </div>
            ))}
          </IsiKartu>
        </Kartu>

        <Kartu>
          <KepalaKartu>
            <div>
              <JudulKartu>Report Menunggu Persetujuan</JudulKartu>
              <DeskripsiKartu>
                {data ? `${data.report_menunggu.jumlah} report belum diposting ke grup` : 'Memuat…'}
              </DeskripsiKartu>
            </div>
          </KepalaKartu>
          <IsiKartu className="space-y-2">
            {(data?.report_menunggu.daftar ?? []).length === 0 && (
              <p className="text-sm text-muted-foreground">Tidak ada report yang menunggu. Semua sudah diputuskan.</p>
            )}
            {(data?.report_menunggu.daftar ?? []).map((r) => (
              <div key={r.id} className="flex items-center justify-between gap-3 rounded-control border px-3 py-2">
                <span className="min-w-0">
                  <span className="block truncate font-medium">{r.grup_nama ?? `Grup #${r.grup_id}`}</span>
                  <span className="block text-xs text-muted-foreground">Dibuat {formatWaktu(r.dibuat_pada)}</span>
                </span>
                <Link to="/report" className="inline-flex items-center gap-1 text-sm font-medium text-primary hover:underline">
                  Tinjau <ArrowRight className="size-4" />
                </Link>
              </div>
            ))}
          </IsiKartu>
        </Kartu>
      </div>
    </>
  )
}
