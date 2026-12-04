import { createFileRoute } from '@tanstack/react-router'
import { Copy, KeyRound, Plus, Trash2 } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KepalaHalaman } from '@/components/layout/kepala-halaman'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import { Lencana } from '@/components/ui/lencana'
import { IsiKonfirmasi, Konfirmasi, PemicuKonfirmasi } from '@/components/ui/keadaan'
import { HalamanTanpaAkses } from '@/components/layout/halaman-galat'
import { useAuth } from '@/lib/auth'
import { formatWaktu, minta, type TokenMcp } from '@/lib/ultiwa-api'

export const Route = createFileRoute('/_app/kunci-api')({
  component: HalamanKunciApi,
})

function tampilWaktu(v: number | string | null): string {
  if (v === null) return 'belum pernah'
  if (typeof v === 'number') return formatWaktu(v)
  const d = new Date(v)
  return Number.isNaN(d.getTime()) ? v : d.toLocaleString('id-ID')
}

function HalamanKunciApi() {
  const { boleh } = useAuth()
  const [token, setToken] = useState<TokenMcp[]>([])
  const [nama, setNama] = useState('')
  const [cakupan, setCakupan] = useState<'baca' | 'baca+ubah'>('baca')
  const [baru, setBaru] = useState<string | null>(null)
  const [sibuk, setSibuk] = useState(false)

  const muat = useCallback(async () => {
    try {
      setToken(await minta<TokenMcp[]>('/api/mcp/token'))
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Token MCP tidak bisa dimuat')
    }
  }, [])

  useEffect(() => {
    void muat()
  }, [muat])

  if (!boleh('pengaturan.lihat')) return <HalamanTanpaAkses />

  async function buat() {
    if (!nama.trim()) {
      toast.error('Nama token wajib diisi')
      return
    }
    setSibuk(true)
    try {
      const hasil = await minta<{ id: number; token: string }>('/api/mcp/token', {
        method: 'POST',
        body: JSON.stringify({ nama: nama.trim(), cakupan }),
      })
      setBaru(hasil.token)
      setNama('')
      await muat()
      toast.success('Token dibuat. Salin sekarang — token utuh hanya tampil sekali.')
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Token gagal dibuat')
    } finally {
      setSibuk(false)
    }
  }

  async function cabut(id: number) {
    try {
      await minta<void>(`/api/mcp/token/${id}`, { method: 'DELETE' })
      toast.success('Token dicabut')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Token gagal dicabut')
    }
  }

  return (
    <>
      <KepalaHalaman
        judul="Kunci API — Token MCP"
        deskripsi="Token untuk server MCP ULTIWA (POST /mcp). Di server hanya tersimpan hash-nya; token utuh hanya tampil sekali saat dibuat."
        remah={[{ label: 'Halaman' }, { label: 'Kunci API' }]}
      />

      <div className="space-y-4">
        <Kartu>
          <KepalaKartu>
            <div>
              <JudulKartu>Buat Token MCP</JudulKartu>
              <DeskripsiKartu>
                Cakupan baca = hanya tool baca. Baca+ubah = termasuk kirim balasan, bank, latihan, dan persetujuan report.
              </DeskripsiKartu>
            </div>
          </KepalaKartu>
          <IsiKartu className="flex flex-wrap items-end gap-3">
            <label className="min-w-52 flex-1 space-y-1">
              <span className="text-sm font-medium">Nama token</span>
              <Masukan value={nama} onChange={(e) => setNama(e.target.value)} placeholder="mis. Claude Code di laptop" />
            </label>
            <label className="space-y-1">
              <span className="text-sm font-medium">Cakupan</span>
              <select
                value={cakupan}
                onChange={(e) => setCakupan(e.target.value as 'baca' | 'baca+ubah')}
                className="block h-10 rounded-control border bg-background px-3 text-sm"
              >
                <option value="baca">baca</option>
                <option value="baca+ubah">baca+ubah</option>
              </select>
            </label>
            <Tombol onClick={() => void buat()} disabled={sibuk}>
              <Plus className="size-4" /> Buat Token
            </Tombol>
          </IsiKartu>
          {baru && (
            <IsiKartu className="border-t">
              <p className="mb-2 flex items-center gap-2 text-sm font-semibold">
                <KeyRound className="size-4" /> Token baru — salin sekarang, tidak akan tampil lagi:
              </p>
              <div className="flex items-center gap-2">
                <code className="min-w-0 flex-1 truncate rounded-control bg-muted px-3 py-2 text-sm">{baru}</code>
                <Tombol
                  varian="garis"
                  onClick={() => {
                    void navigator.clipboard.writeText(baru)
                    toast.success('Token disalin')
                  }}
                >
                  <Copy className="size-4" /> Salin
                </Tombol>
              </div>
            </IsiKartu>
          )}
        </Kartu>

        <Kartu>
          <KepalaKartu>
            <div>
              <JudulKartu>Token yang Ada</JudulKartu>
              <DeskripsiKartu>Setiap panggilan tool MCP tercatat di jejak audit atas nama token.</DeskripsiKartu>
            </div>
          </KepalaKartu>
          <IsiKartu className="space-y-2">
            {token.length === 0 && <p className="text-sm text-muted-foreground">Belum ada token MCP.</p>}
            {token.map((t) => (
              <div key={t.id} className="flex items-center justify-between gap-3 rounded-control border px-3 py-2">
                <span className="min-w-0">
                  <span className="block truncate font-medium">{t.nama}</span>
                  <span className="block text-xs text-muted-foreground">
                    Terakhir dipakai: {tampilWaktu(t.terakhir_dipakai_pada)}
                  </span>
                </span>
                <span className="flex items-center gap-2">
                  <Lencana warna={t.cakupan === 'baca+ubah' ? 'warning' : 'info'}>{t.cakupan}</Lencana>
                  {t.dicabut_pada ? (
                    <Lencana warna="danger">dicabut</Lencana>
                  ) : (
                    <Konfirmasi>
                      <PemicuKonfirmasi asChild>
                        <Tombol varian="garis" ukuran="sm">
                          <Trash2 className="size-4" /> Cabut
                        </Tombol>
                      </PemicuKonfirmasi>
                      <IsiKonfirmasi
                        judul={`Cabut token "${t.nama}"?`}
                        deskripsi="Token ini langsung berhenti bekerja untuk semua klien MCP yang memakainya."
                        labelLanjut="Cabut Token"
                        onLanjut={() => void cabut(t.id)}
                      />
                    </Konfirmasi>
                  )}
                </span>
              </div>
            ))}
          </IsiKartu>
        </Kartu>
      </div>
    </>
  )
}
