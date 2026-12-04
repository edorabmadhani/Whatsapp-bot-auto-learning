import { createFileRoute } from '@tanstack/react-router'
import { Building2, Pencil, Plus, Power, PowerOff, Save, Trash2 } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KolomForm } from '@/components/form/kolom'
import { IsiKonfirmasi, KeadaanKosong, Konfirmasi, PemicuKonfirmasi } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Lencana } from '@/components/ui/lencana'
import { Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import { type Daftar, type SetelanUltiwa, type Usaha, minta } from '@/lib/ultiwa-api'

export const Route = createFileRoute('/_app/usaha')({
  component: HalamanUsaha,
})

function HalamanUsaha() {
  const [setelan, setSetelan] = useState<SetelanUltiwa | null>(null)
  const [daftar, setDaftar] = useState<Usaha[]>([])
  const [namaBaru, setNamaBaru] = useState('')
  const [sibuk, setSibuk] = useState(false)
  // Pola Edit: hanya baris yang diklik Edit yang masuk mode edit.
  const [editId, setEditId] = useState<number | null>(null)
  const [draftNama, setDraftNama] = useState('')

  const muat = useCallback(async () => {
    try {
      const [s, u] = await Promise.all([
        minta<SetelanUltiwa>('/api/pengaturan'),
        minta<Daftar<Usaha>>('/api/usaha?per_halaman=100&termasuk_nonaktif=1'),
      ])
      setSetelan(s)
      setDaftar(u.items)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Usaha tidak bisa dimuat')
    }
  }, [])

  useEffect(() => {
    void muat()
  }, [muat])

  async function tambah() {
    if (!namaBaru.trim()) return
    setSibuk(true)
    try {
      await minta('/api/usaha', { method: 'POST', body: JSON.stringify({ nama: namaBaru.trim() }) })
      setNamaBaru('')
      toast.success('Usaha ditambahkan.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menambah usaha')
    } finally {
      setSibuk(false)
    }
  }

  async function gantiNama(u: Usaha, nama: string) {
    if (!nama.trim()) return
    if (nama.trim() === u.nama) {
      setEditId(null)
      return
    }
    setSibuk(true)
    try {
      await minta(`/api/usaha/${u.id}`, { method: 'PATCH', body: JSON.stringify({ nama: nama.trim() }) })
      setEditId(null)
      toast.success('Nama usaha diperbarui.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal memperbarui usaha')
    } finally {
      setSibuk(false)
    }
  }

  /** Nonaktifkan/Aktifkan: PATCH aktif — semua data usaha utuh. */
  async function alihAktif(u: Usaha, aktif: boolean) {
    setSibuk(true)
    try {
      await minta(`/api/usaha/${u.id}`, { method: 'PATCH', body: JSON.stringify({ aktif }) })
      toast.success(aktif ? 'Usaha diaktifkan.' : 'Usaha dinonaktifkan.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal mengubah status usaha')
    } finally {
      setSibuk(false)
    }
  }

  /** Hapus: DELETE — usaha hilang permanen dari server. */
  async function hapus(u: Usaha) {
    setSibuk(true)
    try {
      await minta(`/api/usaha/${u.id}`, { method: 'DELETE' })
      toast.success('Usaha dihapus permanen.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menghapus usaha')
    } finally {
      setSibuk(false)
    }
  }

  if (!setelan) {
    return (
      <Kartu>
        <IsiKartu>Memuat usaha…</IsiKartu>
      </Kartu>
    )
  }

  if (setelan.mode_usaha === 'satu') {
    return (
      <Kartu>
        <KepalaKartu>
          <div>
            <JudulKartu>Mode satu usaha</JudulKartu>
            <DeskripsiKartu>
              Semua nomor, template, dan percakapan masuk ke usaha bawaan “Utama”. Pemilih dan manajemen usaha
              disembunyikan. Ganti ke mode multi di Pengaturan ULTIWA untuk mengelola banyak usaha.
            </DeskripsiKartu>
          </div>
        </KepalaKartu>
        <IsiKartu>
          {daftar.map((u) => (
            <p key={u.id} className="flex items-center gap-2 text-sm font-semibold">
              <Building2 className="size-4" /> {u.nama}
              <span className="text-xs font-normal text-muted-foreground">({u.slug})</span>
            </p>
          ))}
        </IsiKartu>
      </Kartu>
    )
  }

  return (
    <div className="space-y-4">
      <Kartu>
        <KepalaKartu>
          <div>
            <JudulKartu>Usaha</JudulKartu>
            <DeskripsiKartu>Pengelompokan ringan untuk nomor, template, dan percakapan.</DeskripsiKartu>
          </div>
        </KepalaKartu>
        <IsiKartu className="space-y-4">
          {daftar.length === 0 ? (
            <KeadaanKosong judul="Belum ada usaha" deskripsi="Tambahkan usaha pertama lewat formulir di bawah." ikon={Building2} />
          ) : (
            <ul className="divide-y">
              {daftar.map((u) => (
                <li key={u.id} className="flex flex-wrap items-center justify-between gap-3 py-3">
                  {editId === u.id ? (
                    <form
                      className="flex flex-wrap items-end gap-3"
                      onSubmit={(e) => {
                        e.preventDefault()
                        void gantiNama(u, draftNama)
                      }}
                    >
                      <KolomForm id={`usaha-nama-${u.id}`} label={`Nama usaha (${u.slug})`}>
                        <Masukan
                          id={`usaha-nama-${u.id}`}
                          value={draftNama}
                          onChange={(e) => setDraftNama(e.target.value)}
                          autoFocus
                        />
                      </KolomForm>
                      <Tombol type="submit" varian="garis" disabled={sibuk || !draftNama.trim()}>
                        <Save /> Simpan
                      </Tombol>
                      <Tombol type="button" varian="hantu" disabled={sibuk} onClick={() => setEditId(null)}>
                        Batal
                      </Tombol>
                    </form>
                  ) : (
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-medium">{u.nama}</span>
                      <span className="text-xs text-muted-foreground">({u.slug})</span>
                      {!u.aktif ? (
                        <Lencana warna="netral" ukuran="sm">
                          nonaktif
                        </Lencana>
                      ) : null}
                    </div>
                  )}
                  <div className="flex flex-wrap gap-2">
                    {editId !== u.id ? (
                      <Tombol
                        type="button"
                        varian="garis"
                        disabled={sibuk}
                        onClick={() => {
                          setEditId(u.id)
                          setDraftNama(u.nama)
                        }}
                      >
                        <Pencil /> Edit
                      </Tombol>
                    ) : null}
                    {u.aktif ? (
                      <Konfirmasi>
                        <PemicuKonfirmasi asChild>
                          <Tombol type="button" varian="garis" disabled={sibuk}>
                            <PowerOff /> Nonaktifkan
                          </Tombol>
                        </PemicuKonfirmasi>
                        <IsiKonfirmasi
                          judul={`Nonaktifkan usaha "${u.nama}"?`}
                          deskripsi="Usaha tidak lagi muncul di pemilih. Data nomor, bank, dan percakapan yang menempel tidak dihapus — aktifkan lagi kapan saja dari halaman ini."
                          labelLanjut="Nonaktifkan"
                          onLanjut={() => void alihAktif(u, false)}
                        />
                      </Konfirmasi>
                    ) : (
                      <Tombol type="button" varian="garis" disabled={sibuk} onClick={() => void alihAktif(u, true)}>
                        <Power /> Aktifkan
                      </Tombol>
                    )}
                    <Konfirmasi>
                      <PemicuKonfirmasi asChild>
                        <Tombol type="button" varian="bahaya" disabled={sibuk}>
                          <Trash2 /> Hapus
                        </Tombol>
                      </PemicuKonfirmasi>
                      <IsiKonfirmasi
                        judul={`Hapus usaha "${u.nama}" secara permanen?`}
                        deskripsi="Usaha DIHAPUS PERMANEN dari server: bank jawaban, sumber data, template, dan sesi latihan milik usaha ini ikut terhapus; nomor dan percakapan kehilangan tempelan usahanya. Tidak bisa dikembalikan. Untuk berhenti sementara, pakai Nonaktifkan."
                        labelLanjut="Hapus"
                        onLanjut={() => void hapus(u)}
                      />
                    </Konfirmasi>
                  </div>
                </li>
              ))}
            </ul>
          )}
          <form
            className="flex flex-wrap items-end gap-3 border-t pt-4"
            onSubmit={(e) => {
              e.preventDefault()
              void tambah()
            }}
          >
            <KolomForm id="usaha-baru" label="Nama usaha baru">
              <Masukan
                id="usaha-baru"
                placeholder="mis. Cuci Mobil"
                value={namaBaru}
                onChange={(e) => setNamaBaru(e.target.value)}
              />
            </KolomForm>
            <Tombol type="submit" disabled={sibuk || !namaBaru.trim()}>
              <Plus /> Tambah usaha
            </Tombol>
          </form>
        </IsiKartu>
      </Kartu>
    </div>
  )
}
