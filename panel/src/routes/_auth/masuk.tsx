import { createFileRoute, Navigate, useNavigate } from '@tanstack/react-router'
import { useEffect, useState, type FormEvent } from 'react'
import { z } from 'zod'
import { toast } from 'sonner'
import { TombolGoogle } from '@/components/layout/tombol-google'
import { Tombol } from '@/components/ui/tombol'
import { Peringatan } from '@/components/ui/keadaan'
import { Pemisah } from '@/components/ui/lapisan'
import { Label, Masukan } from '@/components/ui/masukan'
import { KotakCentang } from '@/components/ui/kendali'
import { useAuth } from '@/lib/auth'
import { data } from '@/lib/adapter'
import type { OpsiMasuk } from '@/lib/adapter/kontrak'
import { LABEL_PERAN, PERAN } from '@/config/peran'
import { pesanRamah } from '@/lib/tipe'
import { APP } from '@/config/app'

const skemaCari = z.object({ lanjut: z.string().optional(), galat: z.string().optional() })

function HalamanMasuk() {
  const { masukSandi, masukGoogle, masukPeraga, sudahMasuk } = useAuth()
  const { lanjut, galat } = Route.useSearch()
  const navigate = useNavigate()
  const [opsi, setOpsi] = useState<OpsiMasuk>({ sandi: true, google: false })
  const [email, setEmail] = useState('')
  const [sandi, setSandi] = useState('')
  const [ingat, setIngat] = useState(true)
  const [memuat, setMemuat] = useState(false)
  const [memuatGoogle, setMemuatGoogle] = useState(false)

  useEffect(() => {
    void data.auth.opsiMasuk().then(setOpsi)
  }, [])

  // Memanggil navigate() saat render adalah efek samping di fase render dan
  // bisa memicu loop. <Navigate> menunda perpindahan sampai setelah commit.
  if (sudahMasuk) return <Navigate to="/" replace />

  async function onMasukSandi(e: FormEvent) {
    e.preventDefault()
    setMemuat(true)
    try {
      await masukSandi(email.trim(), sandi, ingat)
      await navigate({ to: lanjut && lanjut.startsWith('/') ? lanjut : '/', replace: true })
    } catch (err) {
      toast.error(pesanRamah(err))
    } finally {
      setMemuat(false)
    }
  }

  async function onMasukGoogle() {
    setMemuatGoogle(true)
    try {
      await masukGoogle(lanjut ?? '/')
      // Driver mock menyelesaikan sesi langsung; driver lain mengalihkan ke Google.
      if (APP.driver === 'mock') await navigate({ to: '/', replace: true })
    } catch (err) {
      toast.error(pesanRamah(err))
    } finally {
      setMemuatGoogle(false)
    }
  }

  async function onPeraga(peran: (typeof PERAN)[number]) {
    if (!masukPeraga) return
    await masukPeraga(peran)
    await navigate({ to: '/', replace: true })
  }

  return (
    <div>
      <h1 className="text-2xl font-extrabold tracking-tight">Selamat datang kembali</h1>
      <p className="mt-2 text-sm text-muted-foreground">Masuk ke panel {APP.nama}.</p>

      {galat === 'terlalu_sering' ? (
        <div className="mt-6">
          <Peringatan varian="perhatian" judul="Terlalu banyak percobaan masuk">
            Tunggu beberapa menit sebelum mencoba masuk lagi.
          </Peringatan>
        </div>
      ) : null}
      {galat === 'akses' ? (
        <div className="mt-6">
          <Peringatan varian="perhatian" judul="Akun tidak terdaftar">
            Email ini belum punya akses. Minta administrator membuat akun lewat perintah{' '}
            <code>pengguna:buat</code> atau menambahkan email ke <code>WABOT_ADMIN_EMAILS</code>.
          </Peringatan>
        </div>
      ) : null}

      <form className="mt-8 space-y-4" onSubmit={(e) => void onMasukSandi(e)}>
        <div>
          <Label htmlFor="email">Email</Label>
          <Masukan
            id="email"
            type="email"
            autoComplete="username"
            required
            className="mt-1.5"
            value={email}
            onChange={(e) => setEmail(e.target.value)}
          />
        </div>
        <div>
          <Label htmlFor="sandi">Sandi</Label>
          <Masukan
            id="sandi"
            type="password"
            autoComplete="current-password"
            required
            className="mt-1.5"
            value={sandi}
            onChange={(e) => setSandi(e.target.value)}
          />
        </div>
        <label className="flex items-center gap-2 text-sm">
          <KotakCentang checked={ingat} onCheckedChange={(v) => setIngat(v === true)} />
          Ingat saya
        </label>
        <Tombol type="submit" className="w-full" memuat={memuat}>
          Masuk
        </Tombol>
      </form>

      {opsi.google ? (
        <>
          <div className="my-6 flex items-center gap-3">
            <Pemisah className="flex-1" />
            <span className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">atau</span>
            <Pemisah className="flex-1" />
          </div>
          <TombolGoogle onKlik={() => void onMasukGoogle()} memuat={memuatGoogle} />
        </>
      ) : null}

      {masukPeraga ? (
        <>
          <div className="my-7 flex items-center gap-3">
            <Pemisah className="flex-1" />
            <span className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
              Mode peraga
            </span>
            <Pemisah className="flex-1" />
          </div>

          <Peringatan varian="perhatian" judul="Driver data: mock">
            Tidak ada backend yang terhubung. Masuk sebagai salah satu peran untuk mencoba
            perbedaan hak aksesnya.
          </Peringatan>

          <div className="mt-4 grid grid-cols-2 gap-2">
            {PERAN.map((p) => (
              <Tombol key={p} varian="halus" ukuran="sm" onClick={() => void onPeraga(p)}>
                {LABEL_PERAN[p]}
              </Tombol>
            ))}
          </div>
        </>
      ) : null}
    </div>
  )
}

export const Route = createFileRoute('/_auth/masuk')({
  component: HalamanMasuk,
  validateSearch: skemaCari,
})
