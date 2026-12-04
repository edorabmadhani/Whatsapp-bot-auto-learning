import { createFileRoute } from '@tanstack/react-router'
import { MessageSquare, Search, Send } from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { toast } from 'sonner'
import { KeadaanKosong } from '@/components/ui/keadaan'
import { IsiKartu, Kartu } from '@/components/ui/kartu'
import { PilihanRingkas } from '@/components/ui/kendali'
import { Dialog, IsiDialog, KakiDialog } from '@/components/ui/lapisan'
import { Lencana } from '@/components/ui/lencana'
import { AreaTeks, Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import {
  type Daftar,
  type DetailPercakapan,
  type Nomor,
  type RingkasanPercakapan,
  type TemplatePesan,
  type Usaha,
  formatJam,
  formatWaktu,
  minta,
} from '@/lib/ultiwa-api'
import { cn } from '@/lib/utils'

export const Route = createFileRoute('/_app/percakapan')({
  component: HalamanPercakapan,
})

function HalamanPercakapan() {
  const [daftar, setDaftar] = useState<RingkasanPercakapan[]>([])
  const [usaha, setUsaha] = useState<Usaha[]>([])
  const [nomor, setNomor] = useState<Nomor[]>([])
  const [cari, setCari] = useState('')
  const [saringUsaha, setSaringUsaha] = useState<string>('')
  const [saringNomor, setSaringNomor] = useState<string>('')
  const [terpilih, setTerpilih] = useState<number | null>(null)
  const [detail, setDetail] = useState<DetailPercakapan | null>(null)
  const [draf, setDraf] = useState('')
  const [konfirmasi, setKonfirmasi] = useState(false)
  const [sibuk, setSibuk] = useState(false)
  const [templates, setTemplates] = useState<TemplatePesan[]>([])
  const [templateId, setTemplateId] = useState<string>('')
  const [parameter, setParameter] = useState('')
  const bawahRef = useRef<HTMLDivElement | null>(null)

  const muatDaftar = useCallback(async () => {
    try {
      const params = new URLSearchParams({ per_halaman: '50' })
      if (cari.trim()) params.set('cari', cari.trim())
      if (saringUsaha) params.set('usaha_id', saringUsaha)
      if (saringNomor) params.set('nomor_id', saringNomor)
      const d = await minta<Daftar<RingkasanPercakapan>>(`/api/percakapan?${params.toString()}`)
      setDaftar(d.items)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Percakapan tidak bisa dimuat')
    }
  }, [cari, saringUsaha, saringNomor])

  const muatDetail = useCallback(async (id: number) => {
    try {
      const d = await minta<DetailPercakapan>(`/api/percakapan/${id}`)
      setDetail(d)
      if (d.usaha_id) {
        const t = await minta<Daftar<TemplatePesan>>(`/api/template?per_halaman=100&usaha_id=${d.usaha_id}`)
        setTemplates(t.items)
      } else {
        const t = await minta<Daftar<TemplatePesan>>('/api/template?per_halaman=100')
        setTemplates(t.items)
      }
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Utas tidak bisa dimuat')
    }
  }, [])

  useEffect(() => {
    void (async () => {
      try {
        const [u, n] = await Promise.all([
          minta<Daftar<Usaha>>('/api/usaha?per_halaman=100'),
          minta<Daftar<Nomor>>('/api/nomor?per_halaman=100'),
        ])
        setUsaha(u.items)
        setNomor(n.items)
      } catch {
        // Filter bersifat tambahan; daftar utama tetap dimuat.
      }
    })()
  }, [])

  useEffect(() => {
    void muatDaftar()
  }, [muatDaftar])

  // Polling cadangan realtime (PRD §9.4): daftar + utas terbuka tiap 5 detik.
  useEffect(() => {
    const t = setInterval(() => {
      void muatDaftar()
      if (terpilih) void muatDetail(terpilih)
    }, 5000)
    return () => clearInterval(t)
  }, [muatDaftar, muatDetail, terpilih])

  useEffect(() => {
    bawahRef.current?.scrollIntoView({ behavior: 'smooth', block: 'end' })
  }, [detail?.pesan.length])

  const templateTerpilih = useMemo(
    () => templates.find((t) => String(t.id) === templateId) ?? null,
    [templates, templateId],
  )

  const modeTemplate = detail !== null && detail.jalur === 'official' && !detail.jendela_terbuka

  async function kirimSekarang() {
    if (!detail) return
    setSibuk(true)
    try {
      if (modeTemplate) {
        if (!templateTerpilih) throw new Error('Pilih template dulu')
        const params = parameter
          .split(',')
          .map((s) => s.trim())
          .filter(Boolean)
        await minta(`/api/percakapan/${detail.id}/balas-template`, {
          method: 'POST',
          body: JSON.stringify({ template_id: templateTerpilih.id, parameter: params }),
        })
      } else {
        await minta(`/api/percakapan/${detail.id}/balas`, {
          method: 'POST',
          body: JSON.stringify({ isi: draf.trim() }),
        })
        setDraf('')
      }
      setKonfirmasi(false)
      toast.success('Pesan terkirim.')
      await Promise.all([muatDaftar(), muatDetail(detail.id)])
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Pesan gagal dikirim')
    } finally {
      setSibuk(false)
    }
  }

  const isiTinjau = useMemo(() => {
    if (!modeTemplate) return draf.trim()
    if (!templateTerpilih) return ''
    let hasil = templateTerpilih.isi
    parameter
      .split(',')
      .map((x) => x.trim())
      .filter(Boolean)
      .forEach((nilai, i) => {
        hasil = hasil.replaceAll(`{{${i + 1}}}`, nilai)
      })
    return hasil
  }, [modeTemplate, draf, templateTerpilih, parameter])

  return (
    <div className="grid gap-4 lg:grid-cols-[340px_1fr]">
      {/* Kolom daftar — tetap terlihat saat utas terbuka (inbox omnichannel). */}
      <Kartu className="flex max-h-[calc(100dvh-10rem)] flex-col">
        <IsiKartu className="space-y-3">
          <div className="relative">
            <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground" />
            <Masukan
              placeholder="Cari kontak atau nama…"
              value={cari}
              onChange={(e) => setCari(e.target.value)}
              className="pl-9"
            />
          </div>
          <div className="flex gap-2">
            <PilihanRingkas
              nilai={saringNomor || undefined}
              placeholder="Semua nomor"
              opsi={nomor.map((n) => ({ nilai: String(n.id), label: n.label ? `${n.nomor} · ${n.label}` : n.nomor }))}
              onUbah={setSaringNomor}
              className="flex-1"
            />
            <PilihanRingkas
              nilai={saringUsaha || undefined}
              placeholder="Semua usaha"
              opsi={usaha.map((u) => ({ nilai: String(u.id), label: u.nama }))}
              onUbah={setSaringUsaha}
              className="flex-1"
            />
          </div>
        </IsiKartu>
        <div className="min-h-0 flex-1 overflow-y-auto border-t">
          {daftar.length === 0 ? (
            <KeadaanKosong
              judul="Belum ada percakapan"
              deskripsi="Pesan masuk dari pelanggan akan muncul di sini."
              ikon={MessageSquare}
            />
          ) : (
            <ul className="divide-y">
              {daftar.map((p) => (
                <li key={p.id}>
                  <button
                    type="button"
                    onClick={() => {
                      setTerpilih(p.id)
                      void muatDetail(p.id)
                    }}
                    className={cn(
                      'w-full px-4 py-3 text-left transition-colors hover:bg-muted/60',
                      terpilih === p.id && 'bg-muted',
                    )}
                  >
                    <span className="flex items-center justify-between gap-2">
                      <span className="truncate text-sm font-semibold">{p.nama_kontak ?? p.kontak}</span>
                      <span className="shrink-0 text-[11px] text-muted-foreground">
                        {formatJam(p.terakhir_pesan_pada)}
                      </span>
                    </span>
                    <span className="mt-0.5 block truncate text-xs text-muted-foreground">
                      {p.cuplikan ?? '—'}
                    </span>
                    <span className="mt-1.5 flex gap-1.5">
                      <Lencana warna={p.jalur === 'official' ? 'success' : 'warning'} ukuran="sm">
                        {p.jalur === 'official' ? 'Official' : 'Unofficial'}
                      </Lencana>
                      <Lencana warna={p.jendela_terbuka ? 'primary' : 'danger'} ukuran="sm">
                        {p.jendela_terbuka ? 'Jendela terbuka' : 'Jendela tutup'}
                      </Lencana>
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      </Kartu>

      {/* Kolom utas */}
      <Kartu className="flex max-h-[calc(100dvh-10rem)] flex-col">
        {!detail ? (
          <KeadaanKosong
            judul="Pilih percakapan"
            deskripsi="Klik satu percakapan di daftar kiri untuk membuka utasnya. Daftar tetap terlihat saat kamu berpindah utas."
            ikon={MessageSquare}
            className="m-auto"
          />
        ) : (
          <>
            <div className="border-b px-4 py-3">
              <div className="flex flex-wrap items-center gap-2">
                <p className="text-sm font-bold">{detail.nama_kontak ?? detail.kontak}</p>
                <span className="text-xs text-muted-foreground">{detail.kontak}</span>
                <Lencana warna={detail.jendela_terbuka ? 'primary' : 'danger'}>
                  {detail.jendela_terbuka
                    ? `Jendela terbuka s/d ${formatWaktu(detail.jendela_kedaluwarsa_pada)}`
                    : 'Di luar jendela 24 jam — hanya template'}
                </Lencana>
              </div>
              <p className="mt-0.5 text-xs text-muted-foreground">
                Lewat nomor {detail.nomor ?? '—'} ({detail.jalur === 'official' ? 'Official · Kirim' : 'Unofficial'})
              </p>
            </div>

            <div className="min-h-0 flex-1 space-y-2 overflow-y-auto px-4 py-4">
              {detail.pesan.map((m) => (
                <div key={m.id} className={cn('flex', m.arah === 'keluar' ? 'justify-end' : 'justify-start')}>
                  <div
                    className={cn(
                      'max-w-[75%] rounded-2xl px-3.5 py-2 text-sm shadow-sm',
                      m.arah === 'keluar' ? 'bg-primary text-primary-foreground' : 'bg-muted text-foreground',
                    )}
                  >
                    <p className="whitespace-pre-wrap">{m.isi ?? '[media]'}</p>
                    <p
                      className={cn(
                        'mt-1 text-right text-[10px]',
                        m.arah === 'keluar' ? 'text-primary-foreground/70' : 'text-muted-foreground',
                      )}
                    >
                      {formatJam(m.waktu)}
                    </p>
                  </div>
                </div>
              ))}
              <div ref={bawahRef} />
            </div>

            <div className="space-y-3 border-t px-4 py-3">
              {modeTemplate ? (
                <div className="flex flex-wrap items-end gap-3">
                  <div className="min-w-52 flex-1">
                    <PilihanRingkas
                      nilai={templateId || undefined}
                      placeholder="Pilih template…"
                      opsi={templates.map((t) => ({ nilai: String(t.id), label: `${t.nama} (${t.bahasa})` }))}
                      onUbah={setTemplateId}
                    />
                  </div>
                  <Masukan
                    placeholder="Parameter, pisahkan koma ({{1}}, {{2}}, …)"
                    value={parameter}
                    onChange={(e) => setParameter(e.target.value)}
                    className="min-w-52 flex-1"
                  />
                  <Tombol type="button" disabled={!templateTerpilih || sibuk} onClick={() => setKonfirmasi(true)}>
                    <Send /> Tinjau & kirim
                  </Tombol>
                </div>
              ) : (
                <div className="flex items-end gap-3">
                  <AreaTeks
                    placeholder="Tulis balasan…"
                    value={draf}
                    onChange={(e) => setDraf(e.target.value)}
                    rows={2}
                    className="flex-1"
                  />
                  <Tombol type="button" disabled={!draf.trim() || sibuk} onClick={() => setKonfirmasi(true)}>
                    <Send /> Tinjau & kirim
                  </Tombol>
                </div>
              )}
              <p className="text-[11px] text-muted-foreground">
                Pesan tidak terkirim pada klik pertama — selalu ada langkah tinjau & konfirmasi.
              </p>
            </div>
          </>
        )}
      </Kartu>

      {/* Dialog konfirmasi — satu-satunya jalan pesan benar-benar terkirim. */}
      <Dialog open={konfirmasi} onOpenChange={setKonfirmasi}>
        <IsiDialog judul="Tinjau pesan sebelum kirim" deskripsi="Periksa tujuan dan isi pesan. Setelah ini pesan langsung terkirim.">
          <div className="space-y-3 text-sm">
            <p>
              <span className="text-muted-foreground">Kepada:</span>{' '}
              <strong>
                {detail?.nama_kontak ?? detail?.kontak} ({detail?.kontak})
              </strong>
            </p>
            <p>
              <span className="text-muted-foreground">Dari nomor:</span> <strong>{detail?.nomor ?? '—'}</strong>
              {modeTemplate ? (
                <>
                  {' '}
                  · template <strong>{templateTerpilih?.nama}</strong>
                </>
              ) : null}
            </p>
            <div className="rounded-control border bg-muted/50 px-3.5 py-2.5 whitespace-pre-wrap">{isiTinjau}</div>
          </div>
          <KakiDialog>
            <Tombol type="button" varian="garis" onClick={() => setKonfirmasi(false)} disabled={sibuk}>
              Batal
            </Tombol>
            <Tombol type="button" onClick={() => void kirimSekarang()} disabled={sibuk} memuat={sibuk}>
              <Send /> Kirim sekarang
            </Tombol>
          </KakiDialog>
        </IsiDialog>
      </Dialog>
    </div>
  )
}
