import { createFileRoute } from '@tanstack/react-router'
import { AlertTriangle, CheckCheck, Eraser, Eye, Trash2 } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KeadaanKosong } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Dialog, IsiDialog, KakiDialog } from '@/components/ui/lapisan'
import { Lencana, type WarnaLencana } from '@/components/ui/lencana'
import { Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import { formatWaktuRelatif } from '@/lib/format'
import { type Daftar, type LogError, formatWaktu, minta } from '@/lib/ultiwa-api'

export const Route = createFileRoute('/_app/log-error')({
  component: HalamanLogError,
})

const SUMBER = [
  'api',
  'worker',
  'ai',
  'mcp',
  'gateway',
  'pengetahuan',
  'ekstrak',
  'latihan',
  'webhook',
  'sistem',
] as const

function warnaLevel(level: string): WarnaLencana {
  if (level === 'error') return 'danger'
  if (level === 'peringatan') return 'warning'
  return 'netral'
}

function HalamanLogError() {
  const [log, setLog] = useState<LogError[]>([])
  const [total, setTotal] = useState(0)
  const [halaman, setHalaman] = useState(1)
  const [level, setLevel] = useState('')
  const [sumber, setSumber] = useState('')
  const [kata, setKata] = useState('')
  const [belumDibaca, setBelumDibaca] = useState(false)
  const [detail, setDetail] = useState<LogError | null>(null)
  const [konfirmasiBersih, setKonfirmasiBersih] = useState(false)
  const [sibuk, setSibuk] = useState(false)

  const muat = useCallback(async () => {
    try {
      const p = new URLSearchParams({ halaman: String(halaman), per_halaman: '25' })
      if (level) p.set('level', level)
      if (sumber) p.set('sumber', sumber)
      if (kata.trim()) p.set('q', kata.trim())
      if (belumDibaca) p.set('hanya_belum_dibaca', 'true')
      const d = await minta<Daftar<LogError>>(`/api/log-error?${p.toString()}`)
      setLog(d.items)
      setTotal(d.total)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Log error tidak bisa dimuat')
    }
  }, [halaman, level, sumber, kata, belumDibaca])

  useEffect(() => {
    void muat()
  }, [muat])

  useEffect(() => {
    setHalaman(1)
  }, [level, sumber, kata, belumDibaca])

  async function tandaiSatu(l: LogError) {
    try {
      await minta('/api/log-error/tandai-dibaca', {
        method: 'POST',
        body: JSON.stringify({ ids: [l.id] }),
      })
      setLog((lama) => lama.map((x) => (x.id === l.id ? { ...x, sudah_dibaca: true } : x)))
      setDetail((d) => (d && d.id === l.id ? { ...d, sudah_dibaca: true } : d))
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menandai')
    }
  }

  async function tandaiSemua() {
    setSibuk(true)
    try {
      const d = await minta<{ ditandai: number }>('/api/log-error/tandai-dibaca', {
        method: 'POST',
        body: JSON.stringify({ semua: true }),
      })
      toast.success(`${d.ditandai} log ditandai sudah dibaca`)
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menandai')
    } finally {
      setSibuk(false)
    }
  }

  async function hapusSatu(l: LogError) {
    try {
      await minta(`/api/log-error/${l.id}`, { method: 'DELETE' })
      toast.success('Log dihapus')
      setDetail(null)
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menghapus')
    }
  }

  async function bersihkan() {
    setSibuk(true)
    try {
      const d = await minta<{ terhapus: number }>('/api/log-error/bersihkan', {
        method: 'POST',
        body: JSON.stringify({ lebih_dari_hari: 30 }),
      })
      toast.success(`${d.terhapus} log lama dibersihkan`)
      setKonfirmasiBersih(false)
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal membersihkan')
    } finally {
      setSibuk(false)
    }
  }

  const totalHalaman = Math.max(1, Math.ceil(total / 25))

  return (
    <Kartu>
      <KepalaKartu>
        <JudulKartu>
          <AlertTriangle className="mr-2 inline h-5 w-5" /> Log Error
        </JudulKartu>
        <DeskripsiKartu>
          Semua kegagalan backend di satu tempat: API, worker, AI, MCP, gateway, pengetahuan.
          Rahasia di konteks selalu tersamar. Log lebih tua dari 30 hari dibersihkan otomatis.
        </DeskripsiKartu>
      </KepalaKartu>
      <IsiKartu className="space-y-4">
        <div className="flex flex-wrap items-center gap-2">
          <select
            className="rounded-md border bg-background px-3 py-2 text-sm"
            value={level}
            onChange={(e) => setLevel(e.target.value)}
            aria-label="Saring level"
          >
            <option value="">Semua level</option>
            <option value="error">error</option>
            <option value="peringatan">peringatan</option>
            <option value="info">info</option>
          </select>
          <select
            className="rounded-md border bg-background px-3 py-2 text-sm"
            value={sumber}
            onChange={(e) => setSumber(e.target.value)}
            aria-label="Saring sumber"
          >
            <option value="">Semua sumber</option>
            {SUMBER.map((s) => (
              <option key={s} value={s}>
                {s}
              </option>
            ))}
          </select>
          <Masukan
            className="min-w-48 flex-1"
            placeholder="Cari di pesan…"
            value={kata}
            onChange={(e) => setKata(e.target.value)}
          />
          <label className="flex items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={belumDibaca}
              onChange={(e) => setBelumDibaca(e.target.checked)}
            />
            Belum dibaca saja
          </label>
          <Tombol type="button" varian="garis" ukuran="sm" onClick={() => void tandaiSemua()} disabled={sibuk}>
            <CheckCheck /> Tandai semua dibaca
          </Tombol>
          <Tombol
            type="button"
            varian="garis"
            ukuran="sm"
            onClick={() => setKonfirmasiBersih(true)}
            disabled={sibuk}
          >
            <Eraser /> Bersihkan &gt; 30 hari
          </Tombol>
        </div>

        {log.length === 0 ? (
          <KeadaanKosong
            judul="Tidak ada log error"
            deskripsi="Belum ada kegagalan yang tercatat pada saringan ini. Kabar baik."
          />
        ) : (
          <div className="space-y-2">
            {log.map((l) => (
              <div
                key={l.id}
                className="flex min-w-0 items-start gap-3 rounded-lg border p-3 text-sm"
              >
                {!l.sudah_dibaca ? (
                  <span className="mt-1.5 size-2 shrink-0 rounded-full bg-danger" aria-label="Belum dibaca" />
                ) : (
                  <span className="mt-1.5 size-2 shrink-0 rounded-full bg-transparent" />
                )}
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <Lencana warna={warnaLevel(l.level)} ukuran="sm">
                      {l.level}
                    </Lencana>
                    <Lencana warna="netral" ukuran="sm">
                      {l.sumber}
                    </Lencana>
                    <span className="text-xs text-muted-foreground" title={formatWaktu(l.dibuat_pada)}>
                      {formatWaktuRelatif(l.dibuat_pada * 1000)} · {formatWaktu(l.dibuat_pada)}
                    </span>
                    {l.usaha_id ? (
                      <span className="text-xs text-muted-foreground">usaha #{l.usaha_id}</span>
                    ) : null}
                    {l.nomor_id ? (
                      <span className="text-xs text-muted-foreground">nomor #{l.nomor_id}</span>
                    ) : null}
                  </div>
                  <p className="mt-1 [overflow-wrap:anywhere]">{l.pesan}</p>
                </div>
                <div className="flex shrink-0 gap-1">
                  <Tombol
                    type="button"
                    varian="hantu"
                    ukuran="ikon-sm"
                    aria-label="Lihat detail"
                    onClick={() => setDetail(l)}
                  >
                    <Eye />
                  </Tombol>
                  {!l.sudah_dibaca ? (
                    <Tombol
                      type="button"
                      varian="hantu"
                      ukuran="ikon-sm"
                      aria-label="Tandai dibaca"
                      onClick={() => void tandaiSatu(l)}
                    >
                      <CheckCheck />
                    </Tombol>
                  ) : null}
                  <Tombol
                    type="button"
                    varian="hantu"
                    ukuran="ikon-sm"
                    aria-label="Hapus log"
                    onClick={() => void hapusSatu(l)}
                  >
                    <Trash2 />
                  </Tombol>
                </div>
              </div>
            ))}
          </div>
        )}

        {total > 25 ? (
          <div className="flex items-center justify-between text-sm text-muted-foreground">
            <span>
              {total} log · halaman {halaman} dari {totalHalaman}
            </span>
            <div className="flex gap-2">
              <Tombol
                type="button"
                varian="garis"
                ukuran="sm"
                disabled={halaman <= 1}
                onClick={() => setHalaman((h) => h - 1)}
              >
                Sebelumnya
              </Tombol>
              <Tombol
                type="button"
                varian="garis"
                ukuran="sm"
                disabled={halaman >= totalHalaman}
                onClick={() => setHalaman((h) => h + 1)}
              >
                Berikutnya
              </Tombol>
            </div>
          </div>
        ) : null}
      </IsiKartu>

      <Dialog open={detail !== null} onOpenChange={(b) => !b && setDetail(null)}>
        <IsiDialog
          judul="Detail Log Error"
          deskripsi={detail ? `${detail.level} · ${detail.sumber} · ${formatWaktu(detail.dibuat_pada)}` : undefined}
          lebar="lg"
        >
          {detail ? (
            <div className="min-w-0 space-y-3 text-sm">
              <p className="[overflow-wrap:anywhere]">{detail.pesan}</p>
              {detail.konteks ? (
                <pre className="max-h-80 overflow-auto rounded-control border bg-muted/50 px-3.5 py-2.5 text-xs [overflow-wrap:anywhere] whitespace-pre-wrap">
                  {JSON.stringify(detail.konteks, null, 2)}
                </pre>
              ) : (
                <p className="text-muted-foreground">Tidak ada konteks tambahan.</p>
              )}
              <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
                <span>ID #{detail.id}</span>
                {detail.usaha_id ? <span>Usaha #{detail.usaha_id}</span> : null}
                {detail.nomor_id ? <span>Nomor #{detail.nomor_id}</span> : null}
                <span>{detail.sudah_dibaca ? 'Sudah dibaca' : 'Belum dibaca'}</span>
              </div>
            </div>
          ) : null}
          <KakiDialog>
            {detail && !detail.sudah_dibaca ? (
              <Tombol type="button" varian="garis" onClick={() => detail && void tandaiSatu(detail)}>
                <CheckCheck /> Tandai dibaca
              </Tombol>
            ) : null}
            {detail ? (
              <Tombol type="button" varian="bahaya" onClick={() => detail && void hapusSatu(detail)}>
                <Trash2 /> Hapus
              </Tombol>
            ) : null}
            <Tombol type="button" onClick={() => setDetail(null)}>
              Tutup
            </Tombol>
          </KakiDialog>
        </IsiDialog>
      </Dialog>

      <Dialog open={konfirmasiBersih} onOpenChange={setKonfirmasiBersih}>
        <IsiDialog
          judul="Bersihkan log lama?"
          deskripsi="Semua log error yang lebih tua dari 30 hari akan dihapus permanen. Tindakan ini tidak bisa dibatalkan."
        >
          <KakiDialog>
            <Tombol type="button" varian="garis" onClick={() => setKonfirmasiBersih(false)} disabled={sibuk}>
              Batal
            </Tombol>
            <Tombol type="button" varian="bahaya" onClick={() => void bersihkan()} disabled={sibuk} memuat={sibuk}>
              <Eraser /> Ya, bersihkan
            </Tombol>
          </KakiDialog>
        </IsiDialog>
      </Dialog>
    </Kartu>
  )
}
