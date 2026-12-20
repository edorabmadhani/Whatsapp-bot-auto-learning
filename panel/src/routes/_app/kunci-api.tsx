import { createFileRoute } from '@tanstack/react-router'
import { Copy, KeyRound, Link2, Plus, Shield, ShieldOff, Trash2 } from 'lucide-react'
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
import { formatWaktu, minta, type KlienOauth, type TokenMcp } from '@/lib/wabot-api'

export const Route = createFileRoute('/_app/kunci-api')({
  component: HalamanKunciApi,
})

function tampilWaktu(v: number | string | null): string {
  if (v === null) return 'belum pernah'
  if (typeof v === 'number') return formatWaktu(v)
  const d = new Date(v)
  return Number.isNaN(d.getTime()) ? v : d.toLocaleString('id-ID')
}

/// Sisa hari menuju kedaluwarsa (negatif = sudah lewat); null bila
/// token tidak punya kedaluwarsa (warisan).
function sisaHari(v: number | string | null): number | null {
  if (v === null) return null
  const t = typeof v === 'number' ? v : new Date(v).getTime() / 1000
  if (Number.isNaN(t)) return null
  return Math.floor((t - Date.now() / 1000) / 86400)
}

function HalamanKunciApi() {
  const { boleh } = useAuth()
  const [token, setToken] = useState<TokenMcp[]>([])
  const [klien, setKlien] = useState<KlienOauth[]>([])
  const [nama, setNama] = useState('')
  const [cakupan, setCakupan] = useState<'baca' | 'baca+ubah'>('baca')
  const [hari, setHari] = useState('90')
  const [baru, setBaru] = useState<string | null>(null)
  const [sibuk, setSibuk] = useState(false)

  const muat = useCallback(async () => {
    try {
      setToken(await minta<TokenMcp[]>('/api/mcp/token'))
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Token MCP tidak bisa dimuat')
    }
    try {
      setKlien(await minta<KlienOauth[]>('/api/oauth/klien'))
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Klien OAuth tidak bisa dimuat')
    }
  }, [])

  useEffect(() => {
    void muat()
  }, [muat])

  if (!boleh('platform.kelola')) return <HalamanTanpaAkses />

  const urlMcp = `${window.location.origin}/mcp`

  async function buat() {
    if (!nama.trim()) {
      toast.error('Nama token wajib diisi')
      return
    }
    const masa = Number(hari)
    if (!Number.isInteger(masa) || masa < 1 || masa > 90) {
      toast.error('Masa berlaku harus 1–90 hari')
      return
    }
    setSibuk(true)
    try {
      const hasil = await minta<{ id: number; token: string }>('/api/mcp/token', {
        method: 'POST',
        body: JSON.stringify({ nama: nama.trim(), cakupan, masa_berlaku_hari: masa }),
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

  async function cabutKlien(id: number) {
    try {
      await minta<void>(`/api/oauth/klien/${id}`, { method: 'DELETE' })
      toast.success('Klien OAuth dicabut — semua tokennya langsung berhenti bekerja')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Klien gagal dicabut')
    }
  }

  async function aturTerlindungiToken(id: number, nilai: boolean) {
    try {
      await minta(`/api/mcp/token/${id}`, {
        method: 'PATCH',
        body: JSON.stringify({ terlindungi: nilai }),
      })
      toast.success(nilai ? 'Token dilindungi — tidak bisa dicabut lewat MCP' : 'Perlindungan token dilepas')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Status terlindungi gagal diubah')
    }
  }

  async function aturTerlindungiKlien(id: number, nilai: boolean) {
    try {
      await minta(`/api/oauth/klien/${id}`, {
        method: 'PATCH',
        body: JSON.stringify({ terlindungi: nilai }),
      })
      toast.success(nilai ? 'Klien dilindungi — tidak bisa dicabut lewat MCP' : 'Perlindungan klien dilepas')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Status terlindungi gagal diubah')
    }
  }

  async function cabutTokenOauth(id: number) {
    try {
      await minta<void>(`/api/oauth/token/${id}`, { method: 'DELETE' })
      toast.success('Token OAuth dicabut')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Token gagal dicabut')
    }
  }

  return (
    <>
      <KepalaHalaman
        judul="Kunci API — MCP"
        deskripsi="Server MCP WaBotLearning mendukung login OAuth 2.1 (disarankan) dan token statis lama. Semua panggilan tool tercatat di jejak audit."
        remah={[{ label: 'Halaman' }, { label: 'Kunci API' }]}
      />

      <div className="space-y-4">
        <Kartu>
          <KepalaKartu>
            <div>
              <JudulKartu className="flex items-center gap-2">
                <Link2 className="size-5" /> Hubungkan lewat OAuth (disarankan)
              </JudulKartu>
              <DeskripsiKartu>
                Klien MCP modern (Claude, ChatGPT, MCP Inspector) cukup diberi URL server — sisanya otomatis:
                klien mendaftar sendiri, Anda menyetujui cakupan akses di halaman persetujuan, dan token
                berumur pendek diterbitkan dengan PKCE. Cakupan: <code>mcp:baca</code> (baca),{' '}
                <code>mcp:tulis</code> (tambah/ubah), <code>mcp:hapus</code> (hapus),{' '}
                <code>mcp:admin</code> (khusus mencabut kredensial lewat MCP).
              </DeskripsiKartu>
            </div>
          </KepalaKartu>
          <IsiKartu className="space-y-2 text-sm">
            <p className="flex flex-wrap items-center gap-2">
              <span className="text-muted-foreground">URL server MCP:</span>
              <code className="rounded-control bg-muted px-2 py-1">{urlMcp}</code>
              <Tombol
                varian="garis"
                ukuran="sm"
                onClick={() => {
                  void navigator.clipboard.writeText(urlMcp)
                  toast.success('URL server MCP disalin')
                }}
              >
                <Copy className="size-4" /> Salin
              </Tombol>
            </p>
            <p className="text-muted-foreground">
              Discovery: <code>/.well-known/oauth-protected-resource</code> &{' '}
              <code>/.well-known/oauth-authorization-server</code> — tidak perlu konfigurasi manual.
            </p>
          </IsiKartu>
          <IsiKartu className="space-y-2 border-t">
            <p className="text-sm font-semibold">Klien OAuth Terhubung</p>
            {klien.length === 0 && (
              <p className="text-sm text-muted-foreground">
                Belum ada klien OAuth. Hubungkan klien MCP Anda ke URL di atas — permintaan persetujuannya
                akan muncul di sini setelah Anda menyetujuinya.
              </p>
            )}
            {klien.map((k) => {
              const aktif = k.token.filter((t) => t.berlaku)
              const terakhir = k.token.reduce<number | null>(
                (maks, t) =>
                  t.terakhir_dipakai_pada !== null && (maks === null || t.terakhir_dipakai_pada > maks)
                    ? t.terakhir_dipakai_pada
                    : maks,
                null,
              )
              return (
                <div key={k.id} className="space-y-2 rounded-control border px-3 py-2">
                  <div className="flex items-center justify-between gap-3">
                    <span className="min-w-0">
                      <span className="block truncate font-medium">{k.nama}</span>
                      <span className="block text-xs text-muted-foreground">
                        <code>{k.client_id}</code> · terdaftar {tampilWaktu(k.dibuat_pada)} · terakhir
                        dipakai: {tampilWaktu(terakhir)}
                      </span>
                    </span>
                    <span className="flex items-center gap-2">
                      <Lencana warna="info">{k.cakupan}</Lencana>
                      {k.terlindungi && <Lencana warna="warning">terlindungi</Lencana>}
                      {k.dicabut_pada ? (
                        <Lencana warna="danger">dicabut</Lencana>
                      ) : (
                        <>
                          <Tombol
                            varian="garis"
                            ukuran="sm"
                            onClick={() => void aturTerlindungiKlien(k.id, !k.terlindungi)}
                          >
                            {k.terlindungi ? <ShieldOff className="size-4" /> : <Shield className="size-4" />}
                            {k.terlindungi ? 'Lepas Perlindungan' : 'Lindungi'}
                          </Tombol>
                          <Konfirmasi>
                            <PemicuKonfirmasi asChild>
                              <Tombol varian="garis" ukuran="sm">
                                <Trash2 className="size-4" /> Cabut Klien
                              </Tombol>
                            </PemicuKonfirmasi>
                            <IsiKonfirmasi
                              judul={`Cabut klien "${k.nama}"?`}
                              deskripsi="Semua token klien ini langsung berhenti bekerja; klien harus menghubungkan ulang dari awal."
                              labelLanjut="Cabut Klien"
                              onLanjut={() => void cabutKlien(k.id)}
                            />
                          </Konfirmasi>
                        </>
                      )}
                    </span>
                  </div>
                  {k.token.length > 0 && (
                    <div className="space-y-1 border-t pt-2">
                      {k.token.map((t) => (
                        <div key={t.id} className="flex items-center justify-between gap-3 text-xs">
                          <span className="text-muted-foreground">
                            Token #{t.id} · {t.cakupan} · dibuat {tampilWaktu(t.dibuat_pada)} ·{' '}
                            {t.dicabut_pada
                              ? 'dicabut'
                              : t.berlaku
                                ? `berlaku s.d. ${tampilWaktu(t.kedaluwarsa_pada)}`
                                : 'kedaluwarsa'}
                          </span>
                          {!t.dicabut_pada && (
                            <Tombol varian="garis" ukuran="sm" onClick={() => void cabutTokenOauth(t.id)}>
                              Cabut
                            </Tombol>
                          )}
                        </div>
                      ))}
                      {aktif.length === 0 && (
                        <p className="text-xs text-muted-foreground">
                          Tidak ada token aktif — klien akan memakai refresh token atau menghubungkan ulang.
                        </p>
                      )}
                    </div>
                  )}
                </div>
              )
            })}
          </IsiKartu>
        </Kartu>

        <Kartu>
          <KepalaKartu>
            <div>
              <JudulKartu>Token Statis (lama)</JudulKartu>
              <DeskripsiKartu>
                Token bearer statis untuk klien yang belum mendukung OAuth. Di server hanya tersimpan
                hash-nya; token utuh hanya tampil sekali saat dibuat. Cakupan baca = hanya tool baca;
                baca+ubah = semua tool termasuk hapus. Token baru selalu punya masa berlaku (bawaan
                90 hari, maks 90). Token warisan tanpa kedaluwarsa ditandai sebagai risiko audit.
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
            <label className="space-y-1">
              <span className="text-sm font-medium">Masa berlaku (hari)</span>
              <Masukan
                type="number"
                min={1}
                max={90}
                value={hari}
                onChange={(e) => setHari(e.target.value)}
                className="w-28"
              />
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
          <IsiKartu className="space-y-2 border-t">
            <p className="text-sm font-semibold">Token yang Ada</p>
            {token.length === 0 && <p className="text-sm text-muted-foreground">Belum ada token MCP statis.</p>}
            {token.map((t) => {
              const sisa = sisaHari(t.kedaluwarsa_pada)
              return (
                <div key={t.id} className="flex items-center justify-between gap-3 rounded-control border px-3 py-2">
                  <span className="min-w-0">
                    <span className="block truncate font-medium">{t.nama}</span>
                    <span className="block text-xs text-muted-foreground">
                      Terakhir dipakai: {tampilWaktu(t.terakhir_dipakai_pada)} ·{' '}
                      {t.kedaluwarsa_pada
                        ? sisa !== null && sisa < 0
                          ? 'sudah kedaluwarsa'
                          : `berlaku s.d. ${tampilWaktu(t.kedaluwarsa_pada)}`
                        : 'tanpa kedaluwarsa'}
                    </span>
                  </span>
                  <span className="flex items-center gap-2">
                    <Lencana warna={t.cakupan === 'baca+ubah' ? 'warning' : 'info'}>{t.cakupan}</Lencana>
                    {!t.dicabut_pada && t.kedaluwarsa_pada === null && (
                      <Lencana warna="danger">tanpa kedaluwarsa — risiko audit</Lencana>
                    )}
                    {!t.dicabut_pada && sisa !== null && sisa >= 0 && sisa <= 14 && (
                      <Lencana warna="warning">kedaluwarsa {sisa <= 0 ? 'hari ini' : `${sisa} hari lagi`}</Lencana>
                    )}
                    {t.terlindungi && <Lencana warna="warning">terlindungi</Lencana>}
                    {t.dicabut_pada ? (
                      <Lencana warna="danger">dicabut</Lencana>
                    ) : (
                      <>
                        <Tombol
                          varian="garis"
                          ukuran="sm"
                          onClick={() => void aturTerlindungiToken(t.id, !t.terlindungi)}
                        >
                          {t.terlindungi ? <ShieldOff className="size-4" /> : <Shield className="size-4" />}
                          {t.terlindungi ? 'Lepas Perlindungan' : 'Lindungi'}
                        </Tombol>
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
                      </>
                    )}
                  </span>
                </div>
              )
            })}
          </IsiKartu>
        </Kartu>
      </div>
    </>
  )
}
