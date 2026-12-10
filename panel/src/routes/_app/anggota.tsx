import { createFileRoute } from '@tanstack/react-router'
import { Copy, Trash2, UserPlus } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KepalaHalaman } from '@/components/layout/kepala-halaman'
import { PemilihUsaha, formatTanggal, tampilGalat } from '@/components/saas/umum'
import { IsiKonfirmasi, KeadaanKosong, Konfirmasi, PemicuKonfirmasi } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Lencana } from '@/components/ui/lencana'
import { Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import { useAuth } from '@/lib/auth'
import { type AnggotaTim, type UndanganTim, minta } from '@/lib/ultiwa-api'

export const Route = createFileRoute('/_app/anggota')({
  component: HalamanAnggota,
})

const PERAN = ['owner', 'admin', 'staf'] as const

function HalamanAnggota() {
  const { pengguna } = useAuth()
  const [usahaId, setUsahaId] = useState<number | null>(null)
  const [anggota, setAnggota] = useState<AnggotaTim[]>([])
  const [undangan, setUndangan] = useState<UndanganTim[]>([])
  const [email, setEmail] = useState('')
  const [peran, setPeran] = useState<string>('staf')
  const [tokenTerakhir, setTokenTerakhir] = useState<string | null>(null)
  const [tokenUndangan, setTokenUndangan] = useState('')
  const [sibuk, setSibuk] = useState(false)

  const peranSaya = pengguna?.membership?.find((m) => m.usaha_id === usahaId)?.peran
  const bolehKelola = pengguna?.superadmin_platform || peranSaya === 'owner' || peranSaya === 'admin'

  const muat = useCallback(async () => {
    if (!usahaId) return
    try {
      const a = await minta<{ items: AnggotaTim[] }>(`/api/usaha/${usahaId}/anggota`)
      setAnggota(a.items)
    } catch (e) {
      tampilGalat(e, 'Anggota tidak bisa dimuat')
    }
    try {
      const u = await minta<{ items: UndanganTim[] }>(`/api/usaha/${usahaId}/undangan`)
      setUndangan(u.items)
    } catch {
      setUndangan([])
    }
  }, [usahaId])

  useEffect(() => {
    void muat()
  }, [muat])

  async function undang() {
    if (!usahaId || !email.trim()) return
    setSibuk(true)
    try {
      const u = await minta<UndanganTim & { token: string }>(`/api/usaha/${usahaId}/undangan`, {
        method: 'POST',
        body: JSON.stringify({ email: email.trim(), peran }),
      })
      setTokenTerakhir(u.token)
      setEmail('')
      toast.success(`Undangan untuk ${u.email} dibuat. Salin tokennya sekarang — hanya tampil sekali.`)
      await muat()
    } catch (e) {
      tampilGalat(e, 'Undangan gagal dibuat')
    } finally {
      setSibuk(false)
    }
  }

  async function ubahPeran(a: AnggotaTim, peranBaru: string) {
    if (!usahaId) return
    setSibuk(true)
    try {
      await minta(`/api/usaha/${usahaId}/anggota/${a.user_id}`, {
        method: 'PATCH',
        body: JSON.stringify({ peran: peranBaru }),
      })
      toast.success(`Peran ${a.email ?? a.nama ?? 'anggota'} diubah ke ${peranBaru}.`)
      await muat()
    } catch (e) {
      tampilGalat(e, 'Peran gagal diubah')
      await muat()
    } finally {
      setSibuk(false)
    }
  }

  async function keluarkan(a: AnggotaTim) {
    if (!usahaId) return
    setSibuk(true)
    try {
      await minta(`/api/usaha/${usahaId}/anggota/${a.user_id}`, { method: 'DELETE' })
      toast.success(`${a.email ?? a.nama ?? 'Anggota'} dikeluarkan dari usaha.`)
      await muat()
    } catch (e) {
      tampilGalat(e, 'Anggota gagal dikeluarkan')
    } finally {
      setSibuk(false)
    }
  }

  async function batalUndangan(u: UndanganTim) {
    if (!usahaId) return
    setSibuk(true)
    try {
      await minta(`/api/usaha/${usahaId}/undangan/${u.id}`, { method: 'DELETE' })
      toast.success(`Undangan ${u.email} dibatalkan.`)
      await muat()
    } catch (e) {
      tampilGalat(e, 'Undangan gagal dibatalkan')
    } finally {
      setSibuk(false)
    }
  }

  async function kirimUlangUndangan(u: UndanganTim) {
    if (!usahaId) return
    setSibuk(true)
    try {
      const hasil = await minta<UndanganTim & { token: string }>(
        `/api/usaha/${usahaId}/undangan/${u.id}/kirim-ulang`,
        { method: 'POST' },
      )
      setTokenTerakhir(hasil.token)
      toast.success(`Undangan ${u.email} dikirim ulang. Token baru tampil di atas.`)
      await muat()
    } catch (e) {
      tampilGalat(e, 'Undangan gagal dikirim ulang')
    } finally {
      setSibuk(false)
    }
  }

  async function terimaUndangan() {
    if (!tokenUndangan.trim()) return
    setSibuk(true)
    try {
      await minta('/api/undangan/terima', {
        method: 'POST',
        body: JSON.stringify({ token: tokenUndangan.trim() }),
      })
      setTokenUndangan('')
      toast.success('Undangan diterima. Anda sekarang anggota usaha tersebut.')
      await muat()
    } catch (e) {
      tampilGalat(e, 'Undangan tidak bisa diterima')
    } finally {
      setSibuk(false)
    }
  }

  return (
    <div className="space-y-4">
      <KepalaHalaman
        judul="Anggota Tim"
        deskripsi="Anggota usaha, peran, dan undangan. Undangan hanya bisa diterima akun Google dengan email yang sama."
        remah={[{ label: 'Langganan' }, { label: 'Anggota Tim' }]}
      />
      <PemilihUsaha nilai={usahaId} onUbah={setUsahaId} />

      <Kartu>
        <KepalaKartu>
          <div>
            <JudulKartu>Anggota</JudulKartu>
            <DeskripsiKartu>Owner dan admin dapat mengubah peran serta mengeluarkan anggota.</DeskripsiKartu>
          </div>
        </KepalaKartu>
        <IsiKartu>
          {anggota.length === 0 ? (
            <KeadaanKosong judul="Belum ada anggota" deskripsi="Anggota usaha akan tampil di sini." />
          ) : (
            <ul className="divide-y">
              {anggota.map((a) => (
                <li key={a.user_id} className="flex flex-wrap items-center justify-between gap-3 py-3">
                  <div>
                    <p className="text-sm font-semibold">{a.nama ?? a.email ?? `Pengguna ${a.user_id}`}</p>
                    <p className="text-xs text-muted-foreground">
                      {a.email ?? '—'} · {a.status}
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    {bolehKelola ? (
                      <select
                        aria-label={`Peran ${a.email ?? a.user_id}`}
                        className="rounded-md border bg-background px-2 py-1.5 text-sm"
                        value={a.peran}
                        disabled={sibuk}
                        onChange={(e) => void ubahPeran(a, e.target.value)}
                      >
                        {PERAN.map((p) => (
                          <option key={p} value={p}>
                            {p}
                          </option>
                        ))}
                      </select>
                    ) : (
                      <Lencana warna="netral" ukuran="sm">
                        {a.peran}
                      </Lencana>
                    )}
                    {bolehKelola ? (
                      <Konfirmasi>
                        <PemicuKonfirmasi asChild>
                          <Tombol type="button" varian="bahaya" ukuran="sm" disabled={sibuk}>
                            <Trash2 /> Keluarkan
                          </Tombol>
                        </PemicuKonfirmasi>
                        <IsiKonfirmasi
                          judul={`Keluarkan ${a.email ?? 'anggota ini'}?`}
                          deskripsi="Anggota langsung kehilangan akses ke usaha ini. Data usaha tidak ikut terhapus."
                          labelLanjut="Keluarkan"
                          onLanjut={() => void keluarkan(a)}
                        />
                      </Konfirmasi>
                    ) : null}
                  </div>
                </li>
              ))}
            </ul>
          )}
        </IsiKartu>
      </Kartu>

      {bolehKelola ? (
        <Kartu>
          <KepalaKartu>
            <div>
              <JudulKartu>Undang anggota</JudulKartu>
              <DeskripsiKartu>
                Token undangan berlaku 7 hari dan hanya tampil sekali. Kirimkan ke email yang diundang.
              </DeskripsiKartu>
            </div>
          </KepalaKartu>
          <IsiKartu className="space-y-3">
            <form
              className="flex flex-wrap gap-2"
              onSubmit={(e) => {
                e.preventDefault()
                void undang()
              }}
            >
              <Masukan
                type="email"
                required
                placeholder="email@contoh.id"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                className="min-w-56 flex-1"
              />
              <select
                aria-label="Peran undangan"
                className="rounded-md border bg-background px-3 py-2"
                value={peran}
                onChange={(e) => setPeran(e.target.value)}
              >
                {PERAN.map((p) => (
                  <option key={p} value={p}>
                    {p}
                  </option>
                ))}
              </select>
              <Tombol type="submit" disabled={sibuk || !email.trim()}>
                <UserPlus /> Undang
              </Tombol>
            </form>
            {tokenTerakhir ? (
              <div className="flex flex-wrap items-center gap-2 rounded-md border bg-muted/40 p-3 text-sm">
                <code className="break-all">{tokenTerakhir}</code>
                <Tombol
                  type="button"
                  varian="garis"
                  ukuran="sm"
                  onClick={() => {
                    void navigator.clipboard?.writeText(tokenTerakhir)
                    toast.success('Token undangan disalin.')
                  }}
                >
                  <Copy /> Salin token
                </Tombol>
              </div>
            ) : null}
            {undangan.length > 0 ? (
              <ul className="divide-y text-sm">
                {undangan.map((u) => (
                  <li key={u.id} className="flex flex-wrap items-center justify-between gap-2 py-2">
                    <span>
                      {u.email} · {u.peran} · {u.status ?? 'menunggu'} · dikirim {u.jumlah_kirim ?? 1}x ·
                      kedaluwarsa {formatTanggal(u.kedaluwarsa_pada)}
                    </span>
                    <span className="flex gap-2">
                      <Tombol type="button" varian="garis" ukuran="sm" disabled={sibuk} onClick={() => void kirimUlangUndangan(u)}>
                        Kirim ulang
                      </Tombol>
                      <Tombol type="button" varian="garis" ukuran="sm" disabled={sibuk} onClick={() => void batalUndangan(u)}>
                        Batalkan
                      </Tombol>
                    </span>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="text-sm text-muted-foreground">Tidak ada undangan aktif.</p>
            )}
          </IsiKartu>
        </Kartu>
      ) : null}

      <Kartu>
        <KepalaKartu>
          <div>
            <JudulKartu>Punya token undangan?</JudulKartu>
            <DeskripsiKartu>Tempel token dari pengundang untuk bergabung ke usahanya.</DeskripsiKartu>
          </div>
        </KepalaKartu>
        <IsiKartu>
          <form
            className="flex flex-wrap gap-2"
            onSubmit={(e) => {
              e.preventDefault()
              void terimaUndangan()
            }}
          >
            <Masukan
              placeholder="ultiwa_und_…"
              value={tokenUndangan}
              onChange={(e) => setTokenUndangan(e.target.value)}
              className="min-w-56 flex-1"
            />
            <Tombol type="submit" disabled={sibuk || !tokenUndangan.trim()}>
              Terima undangan
            </Tombol>
          </form>
        </IsiKartu>
      </Kartu>
    </div>
  )
}
