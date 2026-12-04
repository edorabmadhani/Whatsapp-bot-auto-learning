import { createFileRoute } from '@tanstack/react-router'
import { Check, FileText, Plus, RotateCcw, X } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { IsiKonfirmasi, KeadaanKosong, Konfirmasi, PemicuKonfirmasi } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Tombol } from '@/components/ui/tombol'
import { type Daftar, type Grup, type ReportGrup, type StatusReport, formatWaktu, minta } from '@/lib/ultiwa-api'

export const Route = createFileRoute('/_app/report')({
  component: HalamanReport,
})

const LENCANA: Record<StatusReport, { kelas: string; label: string }> = {
  draf: { kelas: 'bg-slate-200 text-slate-800 dark:bg-slate-700 dark:text-slate-100', label: 'Draf' },
  menunggu: { kelas: 'bg-amber-100 text-amber-800 dark:bg-amber-900 dark:text-amber-200', label: 'Menunggu Persetujuan' },
  disetujui: { kelas: 'bg-sky-100 text-sky-800 dark:bg-sky-900 dark:text-sky-200', label: 'Disetujui' },
  ditolak: { kelas: 'bg-red-100 text-red-800 dark:bg-red-900 dark:text-red-200', label: 'Ditolak' },
  terkirim: { kelas: 'bg-emerald-100 text-emerald-800 dark:bg-emerald-900 dark:text-emerald-200', label: 'Terkirim ke Grup' },
  gagal: { kelas: 'bg-red-100 text-red-800 dark:bg-red-900 dark:text-red-200', label: 'Gagal Terkirim' },
}

function HalamanReport() {
  const [reports, setReports] = useState<ReportGrup[]>([])
  const [grups, setGrups] = useState<Grup[]>([])
  const [grupId, setGrupId] = useState<number | null>(null)
  const [detail, setDetail] = useState<ReportGrup | null>(null)
  const [sibuk, setSibuk] = useState(false)

  const muat = useCallback(async () => {
    try {
      const [r, g] = await Promise.all([
        minta<Daftar<ReportGrup>>('/api/report?per_halaman=100'),
        minta<Daftar<Grup>>('/api/grup?per_halaman=100'),
      ])
      setReports(r.items)
      setGrups(g.items)
      setGrupId((lama) => lama ?? g.items[0]?.id ?? null)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Data report tidak bisa dimuat')
    }
  }, [])

  useEffect(() => {
    void muat()
  }, [muat])

  async function buat() {
    if (!grupId) return
    setSibuk(true)
    try {
      const baru = await minta<ReportGrup>('/api/report/buat', {
        method: 'POST',
        body: JSON.stringify({ grup_id: grupId }),
      })
      toast.success('Report dibuat sebagai DRAF dan dikirim ke WA pemilik. Belum terposting ke grup.')
      await muat()
      setDetail(baru)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Report gagal dibuat')
    } finally {
      setSibuk(false)
    }
  }

  async function aksi(report: ReportGrup, jalan: 'setujui' | 'tolak' | 'buat-ulang') {
    setSibuk(true)
    try {
      const segar = await minta<ReportGrup>(`/api/report/${report.id}/${jalan}`, { method: 'POST' })
      toast.success(
        jalan === 'setujui'
          ? 'Report terposting ke grup.'
          : jalan === 'tolak'
            ? 'Report ditolak — tidak akan terposting.'
            : 'Report dibuat ulang sebagai draf.',
      )
      setDetail(segar)
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Aksi report gagal')
    } finally {
      setSibuk(false)
    }
  }

  const bisaDiputuskan = detail && (detail.status === 'menunggu' || detail.status === 'gagal')

  return (
    <div className="space-y-6">
      <Kartu>
        <KepalaKartu>
          <JudulKartu>
            <FileText className="mr-2 inline h-5 w-5" /> Report Grup
          </JudulKartu>
          <DeskripsiKartu>
            Report selalu dibuat sebagai <strong>DRAF</strong>: draf dikirim ke WA pemilik dan report{' '}
            <strong>tidak akan terposting ke grup</strong> sebelum tombol Setujui &amp; Posting ditekan di halaman ini.
          </DeskripsiKartu>
        </KepalaKartu>
        <IsiKartu>
          <div className="flex flex-wrap items-end gap-3">
            <label className="space-y-1">
              <span className="text-sm font-medium">Grup</span>
              <select
                className="block rounded-md border bg-background px-3 py-2"
                value={grupId ?? ''}
                onChange={(e) => setGrupId(Number(e.target.value))}
              >
                {grups.length === 0 && <option value="">Belum ada grup</option>}
                {grups.map((g) => (
                  <option key={g.id} value={g.id}>
                    {g.nama}
                  </option>
                ))}
              </select>
            </label>
            <Tombol onClick={() => void buat()} disabled={sibuk || !grupId}>
              <Plus className="mr-2 h-4 w-4" /> Buat Report Sekarang
            </Tombol>
          </div>
        </IsiKartu>
      </Kartu>

      <div className="grid gap-6 lg:grid-cols-2">
        <Kartu>
          <KepalaKartu>
            <JudulKartu>Daftar Report</JudulKartu>
          </KepalaKartu>
          <IsiKartu className="space-y-2">
            {reports.length === 0 ? (
              <KeadaanKosong judul="Belum ada report" deskripsi="Buat report pertama lewat formulir di atas, atau tunggu jadwal terbit grup." />
            ) : (
              reports.map((r) => (
                <button
                  key={r.id}
                  onClick={() => setDetail(r)}
                  className={`w-full rounded-lg border p-3 text-left text-sm ${detail?.id === r.id ? 'border-primary' : ''}`}
                >
                  <span className={`mr-2 rounded px-2 py-0.5 text-xs font-medium ${LENCANA[r.status].kelas}`}>
                    {LENCANA[r.status].label}
                  </span>
                  <span className="font-medium">{r.grup_nama ?? 'Grup'}</span>
                  <span className="block pt-1 text-muted-foreground">
                    Periode {formatWaktu(r.periode_mulai)} — {formatWaktu(r.periode_selesai)} · dibuat {formatWaktu(r.dibuat_pada)}
                  </span>
                </button>
              ))
            )}
          </IsiKartu>
        </Kartu>

        <Kartu>
          <KepalaKartu>
            <JudulKartu>Detail Report</JudulKartu>
            {detail && (
              <DeskripsiKartu>
                Status: <strong>{LENCANA[detail.status].label}</strong>
                {detail.status !== 'terkirim' && ' — report ini BELUM terposting ke grup.'}
              </DeskripsiKartu>
            )}
          </KepalaKartu>
          <IsiKartu className="space-y-4">
            {!detail ? (
              <KeadaanKosong judul="Pilih report" deskripsi="Klik salah satu report untuk melihat isi dan memutuskan persetujuan." />
            ) : (
              <>
                <div className="whitespace-pre-wrap rounded-lg border p-3 text-sm">{detail.isi}</div>
                {detail.galat && (
                  <p className="rounded-lg border border-dashed p-3 text-sm text-red-700 dark:text-red-300">
                    Catatan galat: {detail.galat}
                  </p>
                )}
                {detail.dikirim_pada && (
                  <p className="text-sm text-muted-foreground">Terposting ke grup pada {formatWaktu(detail.dikirim_pada)}.</p>
                )}
                {bisaDiputuskan && (
                  <div className="flex flex-wrap gap-2">
                    <Konfirmasi>
                      <PemicuKonfirmasi asChild>
                        <Tombol disabled={sibuk}>
                          <Check className="mr-1 h-4 w-4" /> Setujui &amp; Posting
                        </Tombol>
                      </PemicuKonfirmasi>
                      <IsiKonfirmasi
                        judul="Posting report ke grup?"
                        deskripsi={`Report ini akan dikirim sekarang ke grup "${detail.grup_nama ?? ''}" lewat nomor ${detail.nomor ?? ''}. Tindakan ini tidak bisa dibatalkan.`}
                        labelLanjut="Ya, Posting ke Grup"
                        bahaya={false}
                        onLanjut={() => void aksi(detail, 'setujui')}
                        memuat={sibuk}
                      />
                    </Konfirmasi>
                    <Tombol varian="bahaya" onClick={() => void aksi(detail, 'tolak')} disabled={sibuk}>
                      <X className="mr-1 h-4 w-4" /> Tolak
                    </Tombol>
                    <Tombol varian="garis" onClick={() => void aksi(detail, 'buat-ulang')} disabled={sibuk}>
                      <RotateCcw className="mr-1 h-4 w-4" /> Buat Ulang
                    </Tombol>
                  </div>
                )}
                {detail.status === 'ditolak' && (
                  <p className="text-sm text-muted-foreground">Report ditolak — tidak akan pernah terposting.</p>
                )}
              </>
            )}
          </IsiKartu>
        </Kartu>
      </div>
    </div>
  )
}
