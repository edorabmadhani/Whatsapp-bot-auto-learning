import { createFileRoute } from '@tanstack/react-router'
import { ShieldCheck, X } from 'lucide-react'
import { useEffect, useState } from 'react'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Tombol } from '@/components/ui/tombol'
import { Lencana } from '@/components/ui/lencana'
import { minta, type PermintaanOauth } from '@/lib/wabot-api'

export const Route = createFileRoute('/persetujuan-mcp')({
  component: HalamanPersetujuanMcp,
})

const PENJELASAN_CAKUPAN: Record<string, string> = {
  'mcp:baca': 'Membaca data (daftar, ringkasan, pencarian)',
  'mcp:tulis': 'Menambah & mengubah data, mengirim balasan, menyetujui report/usulan',
  'mcp:hapus': 'Menghapus data secara permanen',
  'mcp:admin': 'Mencabut kredensial (token statis & klien OAuth) lewat MCP — control-plane, berisiko tinggi',
}

function HalamanPersetujuanMcp() {
  const [data, setData] = useState<PermintaanOauth | null>(null)
  const [galat, setGalat] = useState<string | null>(null)
  const [sibuk, setSibuk] = useState(false)

  useEffect(() => {
    minta<PermintaanOauth>('/api/oauth/permintaan')
      .then(setData)
      .catch((e: unknown) =>
        setGalat(e instanceof Error ? e.message : 'Permintaan persetujuan tidak bisa dimuat'),
      )
  }, [])

  async function putuskan(setuju: boolean) {
    setSibuk(true)
    try {
      const hasil = await minta<{ redirect: string }>('/api/oauth/keputusan', {
        method: 'POST',
        body: JSON.stringify({ setuju }),
      })
      window.location.href = hasil.redirect
    } catch (e) {
      setGalat(e instanceof Error ? e.message : 'Keputusan gagal dikirim')
      setSibuk(false)
    }
  }

  return (
    <div className="flex min-h-screen items-center justify-center bg-background p-4">
      <Kartu className="w-full max-w-lg">
        <KepalaKartu>
          <div>
            <JudulKartu className="flex items-center gap-2">
              <ShieldCheck className="size-5" /> Hubungkan Klien MCP
            </JudulKartu>
            <DeskripsiKartu>
              Sebuah aplikasi MCP meminta akses ke WaBotLearning Anda. Periksa baik-baik sebelum menyetujui —
              akses berlaku sampai Anda mencabutnya di halaman Kunci API.
            </DeskripsiKartu>
          </div>
        </KepalaKartu>
        <IsiKartu className="space-y-4">
          {galat && (
            <p className="rounded-control border border-destructive/40 bg-destructive/10 px-3 py-2 text-sm">
              {galat}
            </p>
          )}
          {!data && !galat && <p className="text-sm text-muted-foreground">Memuat permintaan…</p>}
          {data && (
            <>
              <div className="space-y-1 text-sm">
                <p>
                  <span className="text-muted-foreground">Aplikasi:</span>{' '}
                  <span className="font-semibold">{data.nama_klien}</span>
                </p>
                <p className="break-all">
                  <span className="text-muted-foreground">Client ID:</span>{' '}
                  <code className="text-xs">{data.client_id}</code>
                </p>
                <p className="break-all">
                  <span className="text-muted-foreground">Kembali ke:</span>{' '}
                  <code className="text-xs">{data.redirect_uri}</code>
                </p>
              </div>
              <div className="space-y-2">
                <p className="text-sm font-medium">Akses yang diminta:</p>
                {data.cakupan.map((c) => (
                  <div key={c} className="flex items-start gap-2 text-sm">
                    <Lencana warna={c === 'mcp:hapus' || c === 'mcp:admin' ? 'danger' : c === 'mcp:tulis' ? 'warning' : 'info'}>
                      {c}
                    </Lencana>
                    <span className="text-muted-foreground">{PENJELASAN_CAKUPAN[c] ?? c}</span>
                  </div>
                ))}
              </div>
              <div className="flex gap-2 pt-2">
                <Tombol onClick={() => void putuskan(true)} disabled={sibuk} className="flex-1">
                  <ShieldCheck className="size-4" /> Hubungkan
                </Tombol>
                <Tombol varian="garis" onClick={() => void putuskan(false)} disabled={sibuk} className="flex-1">
                  <X className="size-4" /> Batal
                </Tombol>
              </div>
            </>
          )}
        </IsiKartu>
      </Kartu>
    </div>
  )
}
