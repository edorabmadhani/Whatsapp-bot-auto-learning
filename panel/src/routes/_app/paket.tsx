import { createFileRoute } from '@tanstack/react-router'
import { Download, Gauge } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KepalaHalaman } from '@/components/layout/kepala-halaman'
import { LencanaStatusTenant, PemilihUsaha, formatTanggal, tampilGalat } from '@/components/saas/umum'
import { KeadaanKosong, Peringatan } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Progres } from '@/components/ui/progres'
import { Tombol } from '@/components/ui/tombol'
import { type BarisAudit, type RingkasanPemakaian, formatWaktu, minta } from '@/lib/ultiwa-api'

export const Route = createFileRoute('/_app/paket')({
  component: HalamanPaket,
})

function BarisKuota({ label, pakai, limit }: { label: string; pakai: number; limit: number | null }) {
  const persen = limit && limit > 0 ? (pakai / limit) * 100 : 0
  return (
    <div className="space-y-1">
      <div className="flex items-center justify-between text-sm">
        <span>{label}</span>
        <span className="font-medium">
          {pakai.toLocaleString('id-ID')}
          {limit !== null ? ` / ${limit.toLocaleString('id-ID')}` : ''}
        </span>
      </div>
      <Progres nilai={persen} warna={persen >= 90 ? 'danger' : persen >= 70 ? 'warning' : 'primary'} />
    </div>
  )
}

function HalamanPaket() {
  const [usahaId, setUsahaId] = useState<number | null>(null)
  const [data, setData] = useState<RingkasanPemakaian | null>(null)
  const [audit, setAudit] = useState<BarisAudit[]>([])
  const [sibuk, setSibuk] = useState(false)

  const muat = useCallback(async () => {
    if (!usahaId) return
    try {
      setData(await minta<RingkasanPemakaian>(`/api/usaha/${usahaId}/pemakaian`))
    } catch (e) {
      tampilGalat(e, 'Pemakaian tidak bisa dimuat')
    }
    try {
      const a = await minta<{ items: BarisAudit[] }>(`/api/usaha/${usahaId}/audit`)
      setAudit(a.items)
    } catch {
      // Audit hanya untuk admin ke atas; staf tidak perlu melihat galatnya.
      setAudit([])
    }
  }, [usahaId])

  useEffect(() => {
    void muat()
  }, [muat])

  async function ekspor() {
    if (!usahaId) return
    setSibuk(true)
    try {
      const isi = await minta<unknown>(`/api/usaha/${usahaId}/ekspor`)
      const blob = new Blob([JSON.stringify(isi, null, 2)], { type: 'application/json' })
      const url = URL.createObjectURL(blob)
      const a = document.createElement('a')
      a.href = url
      a.download = `ekspor-usaha-${usahaId}.json`
      a.click()
      URL.revokeObjectURL(url)
      toast.success('Ekspor data usaha diunduh.')
    } catch (e) {
      tampilGalat(e, 'Ekspor gagal')
    } finally {
      setSibuk(false)
    }
  }

  const p = data?.pemakaian
  const paket = data?.paket

  return (
    <div className="space-y-4">
      <KepalaHalaman
        judul="Paket & Pemakaian"
        deskripsi="Paket langganan, pemakaian bulan ini, dan ekspor data usaha Anda."
        remah={[{ label: 'Langganan' }, { label: 'Paket & Pemakaian' }]}
        aksi={
          <Tombol type="button" varian="garis" disabled={sibuk || !usahaId} onClick={() => void ekspor()}>
            <Download /> Ekspor data
          </Tombol>
        }
      />
      <PemilihUsaha nilai={usahaId} onUbah={setUsahaId} />
      {!data || !p ? (
        <KeadaanKosong judul="Memuat pemakaian…" deskripsi="Sebentar, data paket usaha sedang diambil." />
      ) : (
        <>
          {data.mode_terbatas ? (
            <Peringatan judul="Usaha dalam mode terbatas">
              {data.alasan_terbatas ?? 'Masa langganan berakhir.'} Auto-reply dan pengiriman berhenti, tetapi data
              tetap bisa dibaca dan diekspor. Hubungi admin ULTIWA untuk perpanjangan manual.
            </Peringatan>
          ) : null}
          <Kartu>
            <KepalaKartu>
              <div>
                <JudulKartu className="flex items-center gap-2">
                  <Gauge className="size-4" /> Paket {paket?.nama ?? '—'}
                  <LencanaStatusTenant status={data.status_tenant} />
                </JudulKartu>
                <DeskripsiKartu>
                  Periode {data.periode}. Trial berakhir {formatTanggal(data.trial_berakhir_pada)}; langganan
                  berakhir {formatTanggal(data.langganan_berakhir_pada)}.
                </DeskripsiKartu>
              </div>
            </KepalaKartu>
            <IsiKartu className="grid gap-4 sm:grid-cols-2">
              <BarisKuota label="Nomor WhatsApp" pakai={p.nomor} limit={paket?.limit_nomor ?? null} />
              <BarisKuota label="Anggota tim" pakai={p.anggota} limit={paket?.limit_anggota ?? null} />
              <BarisKuota label="Dokumen pengetahuan" pakai={p.dokumen} limit={paket?.limit_dokumen ?? null} />
              <BarisKuota label="Grup" pakai={p.grup} limit={paket?.limit_grup ?? null} />
              <BarisKuota
                label="Panggilan AI platform bulan ini"
                pakai={p.panggilan_ai}
                limit={paket?.limit_ai_per_bulan ?? null}
              />
              <div className="space-y-1 text-sm">
                <p>
                  Sisa kuota AI platform: <strong>{data.sisa_ai?.toLocaleString('id-ID') ?? '—'}</strong>
                </p>
                <p className="text-muted-foreground">
                  Provider AI sendiri (BYOK) memakai kunci Anda dan tidak memotong kuota AI platform. Token AI
                  tercatat: {p.token_ai.toLocaleString('id-ID')}.
                </p>
                <p className="text-muted-foreground">
                  Pesan masuk {p.pesan_masuk.toLocaleString('id-ID')} · keluar {p.pesan_keluar.toLocaleString('id-ID')}
                </p>
              </div>
            </IsiKartu>
          </Kartu>
          {audit.length > 0 ? (
            <Kartu>
              <KepalaKartu>
                <div>
                  <JudulKartu>Audit usaha</JudulKartu>
                  <DeskripsiKartu>Aksi terakhir pada usaha ini.</DeskripsiKartu>
                </div>
              </KepalaKartu>
              <IsiKartu>
                <ul className="divide-y text-sm">
                  {audit.slice(0, 30).map((a) => (
                    <li key={a.id} className="flex flex-wrap justify-between gap-2 py-2">
                      <span>
                        <strong>{a.aksi}</strong> · {a.aktor_email ?? '—'}
                      </span>
                      <span className="text-muted-foreground">{formatWaktu(a.waktu)}</span>
                    </li>
                  ))}
                </ul>
              </IsiKartu>
            </Kartu>
          ) : null}
        </>
      )}
    </div>
  )
}
