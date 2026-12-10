import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Tombol } from '@/components/ui/tombol'
import { minta } from '@/lib/ultiwa-api'
import { tampilGalat } from './umum'

interface Funnel {
  terdaftar: number
  menunggu_persetujuan: number
  punya_usaha: number
  usaha_dibuat: number
  trial_aktif: number
  aktif_berbayar: number
  kedaluwarsa: number
  ditangguhkan: number
}
interface Invoice {
  id: number
  nomor: string
  usaha_id: number
  jumlah: number | null
  status: string
}
interface Tiket {
  id: number
  nama: string
  email: string
  subjek: string
  pesan: string
  status: string
}

export function PlatformAudit() {
  const [funnel, setFunnel] = useState<Funnel | null>(null)
  const [invoice, setInvoice] = useState<Invoice[]>([])
  const [tiket, setTiket] = useState<Tiket[]>([])
  const [galat, setGalat] = useState<Record<string, string>>({})

  const muat = useCallback(async () => {
    const [f, i, t] = await Promise.allSettled([
      minta<Funnel>('/api/platform/funnel'),
      minta<{ items: Invoice[] }>('/api/platform/invoice'),
      minta<{ items: Tiket[] }>('/api/platform/tiket'),
    ])
    const g: Record<string, string> = {}
    if (f.status === 'fulfilled') setFunnel(f.value)
    else g.funnel = f.reason instanceof Error ? f.reason.message : 'galat'
    if (i.status === 'fulfilled') setInvoice(i.value.items)
    else g.invoice = i.reason instanceof Error ? i.reason.message : 'galat'
    if (t.status === 'fulfilled') setTiket(t.value.items)
    else g.tiket = t.reason instanceof Error ? t.reason.message : 'galat'
    setGalat(g)
  }, [])

  useEffect(() => {
    void muat()
  }, [muat])

  async function tandaiLunas(inv: Invoice) {
    try {
      await minta(`/api/platform/invoice/${inv.id}`, {
        method: 'PATCH',
        body: JSON.stringify({ status: 'lunas' }),
      })
      toast.success(`Invoice ${inv.nomor} ditandai lunas.`)
      await muat()
    } catch (e) {
      tampilGalat(e, 'Invoice gagal diubah')
    }
  }

  async function ubahTiket(t: Tiket, status: string) {
    try {
      await minta(`/api/platform/tiket/${t.id}`, { method: 'PATCH', body: JSON.stringify({ status }) })
      toast.success(`Tiket "${t.subjek}" menjadi ${status}.`)
      await muat()
    } catch (e) {
      tampilGalat(e, 'Tiket gagal diubah')
    }
  }

  return (
    <>
      <Kartu>
        <KepalaKartu>
          <div>
            <JudulKartu>Funnel pendaftaran</JudulKartu>
            <DeskripsiKartu>Register sampai konversi, dari data nyata.</DeskripsiKartu>
          </div>
        </KepalaKartu>
        <IsiKartu>
          {galat.funnel ? <p className="text-sm text-danger">Funnel gagal dimuat: {galat.funnel}</p> : null}
          {funnel ? (
            <ul className="grid grid-cols-2 gap-2 text-sm sm:grid-cols-4">
              <li>Terdaftar: <strong>{funnel.terdaftar}</strong></li>
              <li>Menunggu: <strong>{funnel.menunggu_persetujuan}</strong></li>
              <li>Punya usaha: <strong>{funnel.punya_usaha}</strong></li>
              <li>Usaha dibuat: <strong>{funnel.usaha_dibuat}</strong></li>
              <li>Trial aktif: <strong>{funnel.trial_aktif}</strong></li>
              <li>Aktif berbayar: <strong>{funnel.aktif_berbayar}</strong></li>
              <li>Kedaluwarsa: <strong>{funnel.kedaluwarsa}</strong></li>
              <li>Ditangguhkan: <strong>{funnel.ditangguhkan}</strong></li>
            </ul>
          ) : (
            <p className="text-sm text-muted-foreground">Memuat funnel…</p>
          )}
        </IsiKartu>
      </Kartu>

      <Kartu>
        <KepalaKartu>
          <div>
            <JudulKartu>Invoice manual</JudulKartu>
            <DeskripsiKartu>Pembayaran manual tercatat, tanpa payment gateway.</DeskripsiKartu>
          </div>
        </KepalaKartu>
        <IsiKartu>
          {galat.invoice ? <p className="text-sm text-danger">Invoice gagal dimuat: {galat.invoice}</p> : null}
          {invoice.length === 0 ? (
            <p className="text-sm text-muted-foreground">Belum ada invoice.</p>
          ) : (
            <ul className="divide-y text-sm">
              {invoice.map((inv) => (
                <li key={inv.id} className="flex flex-wrap items-center justify-between gap-2 py-2">
                  <span>
                    {inv.nomor} · usaha {inv.usaha_id} ·{' '}
                    {inv.jumlah == null ? 'jumlah belum diatur' : `Rp${inv.jumlah.toLocaleString('id-ID')}`} · {inv.status}
                  </span>
                  {inv.status === 'terbit' ? (
                    <Tombol type="button" varian="garis" ukuran="sm" onClick={() => void tandaiLunas(inv)}>
                      Tandai lunas
                    </Tombol>
                  ) : null}
                </li>
              ))}
            </ul>
          )}
        </IsiKartu>
      </Kartu>

      <Kartu>
        <KepalaKartu>
          <div>
            <JudulKartu>Tiket bantuan</JudulKartu>
            <DeskripsiKartu>Helpdesk minimal dari halaman bantuan publik.</DeskripsiKartu>
          </div>
        </KepalaKartu>
        <IsiKartu>
          {galat.tiket ? <p className="text-sm text-danger">Tiket gagal dimuat: {galat.tiket}</p> : null}
          {tiket.length === 0 ? (
            <p className="text-sm text-muted-foreground">Belum ada tiket.</p>
          ) : (
            <ul className="divide-y text-sm">
              {tiket.map((t) => (
                <li key={t.id} className="py-2">
                  <strong>{t.subjek}</strong> · {t.nama} &lt;{t.email}&gt; · {t.status}
                  <div className="text-muted-foreground">{t.pesan}</div>
                  {t.status !== 'selesai' ? (
                    <div className="mt-1 flex gap-2">
                      {t.status === 'baru' ? (
                        <Tombol type="button" varian="garis" ukuran="sm" onClick={() => void ubahTiket(t, 'diproses')}>
                          Proses
                        </Tombol>
                      ) : null}
                      <Tombol type="button" varian="garis" ukuran="sm" onClick={() => void ubahTiket(t, 'selesai')}>
                        Selesai
                      </Tombol>
                    </div>
                  ) : null}
                </li>
              ))}
            </ul>
          )}
        </IsiKartu>
      </Kartu>
    </>
  )
}
