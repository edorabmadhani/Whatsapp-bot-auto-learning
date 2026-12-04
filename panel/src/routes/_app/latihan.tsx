import { createFileRoute } from '@tanstack/react-router'
import { Check, GraduationCap, Play, X } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KeadaanKosong } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import { type Daftar, type DetailLatihan, type SesiLatihan, type Usaha, formatWaktu, minta } from '@/lib/ultiwa-api'

export const Route = createFileRoute('/_app/latihan')({
  component: HalamanLatihan,
})

function lencanaMode(mode: string) {
  return mode === 'ujian'
    ? 'bg-amber-100 text-amber-800 dark:bg-amber-900 dark:text-amber-200'
    : 'bg-sky-100 text-sky-800 dark:bg-sky-900 dark:text-sky-200'
}

function HalamanLatihan() {
  const [usaha, setUsaha] = useState<Usaha[]>([])
  const [usahaId, setUsahaId] = useState<number | null>(null)
  const [mode, setMode] = useState<'latihan' | 'ujian'>('latihan')
  const [topik, setTopik] = useState('')
  const [giliran, setGiliran] = useState(5)
  const [sesi, setSesi] = useState<SesiLatihan[]>([])
  const [detail, setDetail] = useState<DetailLatihan | null>(null)
  const [sibuk, setSibuk] = useState(false)

  const muatDaftar = useCallback(async () => {
    try {
      const [u, d] = await Promise.all([
        minta<Daftar<Usaha>>('/api/usaha?per_halaman=100'),
        minta<Daftar<SesiLatihan>>('/api/latihan?per_halaman=100'),
      ])
      setUsaha(u.items)
      setUsahaId((lama) => lama ?? u.items[0]?.id ?? null)
      setSesi(d.items)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Data latihan tidak bisa dimuat')
    }
  }, [])

  const muatDetail = useCallback(async (id: number) => {
    try {
      setDetail(await minta<DetailLatihan>(`/api/latihan/${id}`))
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Detail sesi tidak bisa dimuat')
    }
  }, [])

  useEffect(() => {
    void muatDaftar()
  }, [muatDaftar])

  // Polling selama sesi terpilih masih berjalan.
  useEffect(() => {
    if (!detail || detail.status !== 'berjalan') return
    const t = setInterval(() => {
      void muatDetail(detail.id)
      void muatDaftar()
    }, 3000)
    return () => clearInterval(t)
  }, [detail, muatDetail, muatDaftar])

  async function mulai() {
    if (!usahaId) return
    setSibuk(true)
    try {
      const baru = await minta<SesiLatihan>('/api/latihan', {
        method: 'POST',
        body: JSON.stringify({ usaha_id: usahaId, mode, topik: topik.trim() || null, jumlah_giliran: giliran }),
      })
      toast.success('Sesi dimulai. Bot siswa dan juri sedang bekerja.')
      setTopik('')
      await muatDaftar()
      await muatDetail(baru.id)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Sesi gagal dimulai')
    } finally {
      setSibuk(false)
    }
  }

  async function putuskan(usulanId: number, aksi: 'setujui' | 'tolak') {
    if (!detail) return
    setSibuk(true)
    try {
      await minta(`/api/latihan/${detail.id}/usulan/${usulanId}/${aksi}`, { method: 'POST' })
      toast.success(aksi === 'setujui' ? 'Usulan masuk ke bank jawaban.' : 'Usulan ditolak.')
      await muatDetail(detail.id)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Keputusan gagal disimpan')
    } finally {
      setSibuk(false)
    }
  }

  return (
    <div className="space-y-6">
      <Kartu>
        <KepalaKartu>
          <JudulKartu>
            <GraduationCap className="mr-2 inline h-5 w-5" /> Latihan &amp; Ujian
          </JudulKartu>
          <DeskripsiKartu>
            Bot siswa berlatih melawan CS ULTIWA (bank jawaban + AI), bot juri menilai dan mengusulkan koreksi bank.
            Semua berjalan internal — tidak ada pesan WhatsApp yang dikirim.
          </DeskripsiKartu>
        </KepalaKartu>
        <IsiKartu className="space-y-4">
          <div className="flex flex-wrap items-end gap-3">
            <label className="space-y-1">
              <span className="text-sm font-medium">Usaha</span>
              <select
                className="block rounded-md border bg-background px-3 py-2"
                value={usahaId ?? ''}
                onChange={(e) => setUsahaId(Number(e.target.value))}
              >
                {usaha.map((u) => (
                  <option key={u.id} value={u.id}>
                    {u.nama}
                  </option>
                ))}
              </select>
            </label>
            <label className="space-y-1">
              <span className="text-sm font-medium">Mode</span>
              <select
                className="block rounded-md border bg-background px-3 py-2"
                value={mode}
                onChange={(e) => setMode(e.target.value as 'latihan' | 'ujian')}
              >
                <option value="latihan">Latihan</option>
                <option value="ujian">Ujian</option>
              </select>
            </label>
            <label className="flex-1 space-y-1">
              <span className="text-sm font-medium">Topik (opsional)</span>
              <Masukan value={topik} onChange={(e) => setTopik(e.target.value)} placeholder="mis. tanya harga dan jam buka" />
            </label>
            <label className="space-y-1">
              <span className="text-sm font-medium">Jumlah giliran</span>
              <Masukan type="number" min={1} max={10} value={giliran} onChange={(e) => setGiliran(Number(e.target.value))} className="w-24" />
            </label>
            <Tombol onClick={() => void mulai()} disabled={sibuk || !usahaId}>
              <Play className="mr-2 h-4 w-4" /> Mulai Sesi
            </Tombol>
          </div>
        </IsiKartu>
      </Kartu>

      <div className="grid gap-6 lg:grid-cols-2">
        <Kartu>
          <KepalaKartu>
            <JudulKartu>Daftar Sesi</JudulKartu>
          </KepalaKartu>
          <IsiKartu className="space-y-2">
            {sesi.length === 0 ? (
              <KeadaanKosong judul="Belum ada sesi" deskripsi="Mulai sesi pertama lewat formulir di atas." />
            ) : (
              sesi.map((s) => (
                <button
                  key={s.id}
                  onClick={() => void muatDetail(s.id)}
                  className={`w-full rounded-lg border p-3 text-left text-sm ${detail?.id === s.id ? 'border-primary' : ''}`}
                >
                  <span className={`mr-2 rounded px-2 py-0.5 text-xs font-medium ${lencanaMode(s.mode)}`}>{s.mode}</span>
                  <span className="font-medium">{s.status}</span> · {formatWaktu(s.dibuat_pada)}
                  {s.topik && <span className="text-muted-foreground"> · {s.topik}</span>}
                  {s.mode === 'ujian' && s.skor !== null && s.skor !== undefined && (
                    <span className="block pt-1">
                      Skor <strong>{Math.round(s.skor)}</strong> — {s.lulus ? 'Lulus' : 'Tidak lulus'}
                    </span>
                  )}
                </button>
              ))
            )}
          </IsiKartu>
        </Kartu>

        <Kartu>
          <KepalaKartu>
            <JudulKartu>Detail Sesi</JudulKartu>
            {detail?.mode === 'ujian' && detail.skor !== null && detail.skor !== undefined && (
              <DeskripsiKartu>
                Skor ujian: <strong>{Math.round(detail.skor)}</strong> — {detail.lulus ? 'Lulus' : 'Tidak lulus'}
              </DeskripsiKartu>
            )}
          </KepalaKartu>
          <IsiKartu className="space-y-4">
            {!detail ? (
              <KeadaanKosong judul="Pilih sesi" deskripsi="Klik salah satu sesi untuk melihat transkrip dan penilaian juri." />
            ) : (
              <>
                {detail.status === 'berjalan' && <p className="text-sm text-muted-foreground">Sesi sedang berjalan… halaman ini menyegar otomatis.</p>}
                <div className="space-y-2">
                  {detail.pesan
                    .filter((p) => p.peran !== 'juri')
                    .map((p) => (
                      <div key={p.id} className={`flex ${p.peran === 'cs' ? 'justify-end' : 'justify-start'}`}>
                        <div
                          className={`max-w-[85%] rounded-2xl px-3 py-2 text-sm ${
                            p.peran === 'cs' ? 'bg-primary text-primary-foreground' : 'bg-muted'
                          }`}
                        >
                          <div className="mb-1 text-xs opacity-70">
                            {p.peran === 'cs' ? 'CS' : 'Siswa (pelanggan)'}
                            {p.skor_giliran !== null &&
                              p.skor_giliran !== undefined &&
                              ` · skor ${Math.round(p.skor_giliran)}`}
                          </div>
                          {p.isi}
                        </div>
                      </div>
                    ))}
                </div>
                {detail.ringkasan_juri && (
                  <div className="rounded-lg border border-dashed p-3 text-sm">
                    <div className="mb-1 font-medium">Penilaian Juri</div>
                    <p className="whitespace-pre-wrap text-muted-foreground">{detail.ringkasan_juri}</p>
                  </div>
                )}
                {detail.usulan.length > 0 && (
                  <div className="space-y-2">
                    <div className="font-medium">Usulan Koreksi Bank</div>
                    {detail.usulan.map((u) => (
                      <div key={u.id} className="rounded-lg border p-3 text-sm">
                        <div>
                          <strong>Pemicu:</strong> {u.pemicu}
                          {u.kata_unit && <span className="text-muted-foreground"> (unit: {u.kata_unit})</span>}
                        </div>
                        <div>
                          <strong>Jawaban:</strong> {u.jawaban}
                        </div>
                        <div className="pt-2">
                          {u.status === 'menunggu' ? (
                            <span className="flex gap-2">
                              <Tombol ukuran="sm" onClick={() => void putuskan(u.id, 'setujui')} disabled={sibuk}>
                                <Check className="mr-1 h-4 w-4" /> Setujui
                              </Tombol>
                              <Tombol ukuran="sm" varian="garis" onClick={() => void putuskan(u.id, 'tolak')} disabled={sibuk}>
                                <X className="mr-1 h-4 w-4" /> Tolak
                              </Tombol>
                            </span>
                          ) : (
                            <span className="text-muted-foreground">
                              {u.status === 'disetujui' ? 'Disetujui — sudah masuk bank jawaban.' : 'Ditolak.'}
                            </span>
                          )}
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </>
            )}
          </IsiKartu>
        </Kartu>
      </div>
    </div>
  )
}
