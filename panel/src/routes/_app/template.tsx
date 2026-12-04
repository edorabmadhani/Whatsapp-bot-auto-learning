import { createFileRoute } from '@tanstack/react-router'
import { FileText, Pencil, Plus, Power, PowerOff, Save, Trash2, X } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KolomForm } from '@/components/form/kolom'
import { IsiKonfirmasi, KeadaanKosong, Konfirmasi, PemicuKonfirmasi } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import { type Daftar, type TemplatePesan, type Usaha, minta } from '@/lib/ultiwa-api'

export const Route = createFileRoute('/_app/template')({
  component: HalamanTemplate,
})

function HalamanTemplate() {
  const [usaha, setUsaha] = useState<Usaha[]>([])
  const [usahaId, setUsahaId] = useState<number | null>(null)
  const [daftar, setDaftar] = useState<TemplatePesan[]>([])
  const [nama, setNama] = useState('')
  const [bahasa, setBahasa] = useState('id')
  const [isi, setIsi] = useState('')
  const [editId, setEditId] = useState<number | null>(null)
  const [sibuk, setSibuk] = useState(false)

  const muat = useCallback(async () => {
    try {
      const u = await minta<Daftar<Usaha>>('/api/usaha?per_halaman=100')
      setUsaha(u.items)
      const aktif = usahaId ?? u.items[0]?.id ?? null
      setUsahaId(aktif)
      const t = await minta<Daftar<TemplatePesan>>(
        aktif
          ? `/api/template?usaha_id=${aktif}&per_halaman=100&termasuk_nonaktif=1`
          : '/api/template?per_halaman=100&termasuk_nonaktif=1',
      )
      setDaftar(t.items)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Template tidak bisa dimuat')
    }
  }, [usahaId])

  useEffect(() => {
    void muat()
  }, [muat])

  function mulaiEdit(t: TemplatePesan) {
    setEditId(t.id)
    setNama(t.nama)
    setBahasa(t.bahasa)
    setIsi(t.isi)
  }

  function batalEdit() {
    setEditId(null)
    setNama('')
    setBahasa('id')
    setIsi('')
  }

  async function simpan() {
    if (!nama.trim() || !isi.trim()) return
    setSibuk(true)
    try {
      if (editId) {
        await minta(`/api/template/${editId}`, {
          method: 'PATCH',
          body: JSON.stringify({ nama: nama.trim(), bahasa: bahasa.trim() || 'id', isi: isi.trim() }),
        })
        toast.success('Template diperbarui.')
      } else {
        await minta('/api/template', {
          method: 'POST',
          body: JSON.stringify({
            usaha_id: usahaId,
            nama: nama.trim(),
            bahasa: bahasa.trim() || 'id',
            isi: isi.trim(),
          }),
        })
        toast.success('Template ditambahkan.')
      }
      batalEdit()
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menyimpan template')
    } finally {
      setSibuk(false)
    }
  }

  /** Nonaktifkan/Aktifkan: PATCH aktif — template tetap tersimpan. */
  async function alihAktif(t: TemplatePesan, aktif: boolean) {
    setSibuk(true)
    try {
      await minta(`/api/template/${t.id}`, { method: 'PATCH', body: JSON.stringify({ aktif }) })
      toast.success(aktif ? 'Template diaktifkan.' : 'Template dinonaktifkan.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal mengubah status template')
    } finally {
      setSibuk(false)
    }
  }

  /** Hapus: DELETE — template hilang permanen dari server. */
  async function hapus(t: TemplatePesan) {
    setSibuk(true)
    try {
      await minta(`/api/template/${t.id}`, { method: 'DELETE' })
      toast.success('Template dihapus permanen.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menghapus template')
    } finally {
      setSibuk(false)
    }
  }

  return (
    <div className="space-y-6">
      <div className="flex items-center gap-2">
        <span className="font-medium">Usaha:</span>
        <select
          className="rounded-md border bg-background px-3 py-2"
          value={usahaId ?? ''}
          onChange={(e) => setUsahaId(Number(e.target.value))}
        >
          {usaha.map((u) => (
            <option key={u.id} value={u.id}>
              {u.nama}
            </option>
          ))}
        </select>
      </div>

      <Kartu>
        <KepalaKartu>
          <JudulKartu>
            <FileText className="mr-2 inline h-5 w-5" /> Template Pesan
          </JudulKartu>
          <DeskripsiKartu>
            Template untuk nomor official di luar jendela 24 jam — dipilih dari halaman Percakapan saat membalas.
            Nama template harus sama dengan yang terdaftar di Kirim/WhatsApp.
          </DeskripsiKartu>
        </KepalaKartu>
        <IsiKartu className="space-y-4">
          {daftar.length === 0 ? (
            <KeadaanKosong judul="Belum ada template" deskripsi="Tambahkan template pertama di formulir bawah." />
          ) : (
            daftar.map((t) => (
              <div key={t.id} className="rounded-lg border p-3">
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <div className="font-medium">
                      {t.nama} <span className="text-xs text-muted-foreground">({t.bahasa})</span>
                      {t.aktif ? null : (
                        <span className="ml-2 rounded bg-muted px-1.5 py-0.5 text-xs text-muted-foreground">nonaktif</span>
                      )}
                    </div>
                    <div className="text-sm text-muted-foreground">{t.isi}</div>
                  </div>
                  <div className="flex gap-1">
                    <Tombol ukuran="sm" varian="garis" onClick={() => mulaiEdit(t)} disabled={sibuk}>
                      <Pencil className="h-4 w-4" />
                    </Tombol>
                    {t.aktif ? (
                      <Konfirmasi>
                        <PemicuKonfirmasi asChild>
                          <Tombol ukuran="sm" varian="garis" disabled={sibuk}>
                            <PowerOff className="h-4 w-4" />
                          </Tombol>
                        </PemicuKonfirmasi>
                        <IsiKonfirmasi
                          judul={`Nonaktifkan template "${t.nama}"?`}
                          deskripsi="Template tidak lagi bisa dipilih untuk balasan di luar jendela 24 jam. Template tetap tersimpan — aktifkan lagi kapan saja dari halaman ini."
                          labelLanjut="Nonaktifkan"
                          onLanjut={() => void alihAktif(t, false)}
                        />
                      </Konfirmasi>
                    ) : (
                      <Tombol ukuran="sm" varian="garis" disabled={sibuk} onClick={() => void alihAktif(t, true)}>
                        <Power className="h-4 w-4" />
                      </Tombol>
                    )}
                    <Konfirmasi>
                      <PemicuKonfirmasi asChild>
                        <Tombol ukuran="sm" varian="bahaya" disabled={sibuk}>
                          <Trash2 className="h-4 w-4" />
                        </Tombol>
                      </PemicuKonfirmasi>
                      <IsiKonfirmasi
                        judul={`Hapus template "${t.nama}" secara permanen?`}
                        deskripsi="Template DIHAPUS PERMANEN dari server dan tidak bisa dikembalikan. Untuk berhenti sementara, pakai Nonaktifkan."
                        labelLanjut="Hapus"
                        onLanjut={() => void hapus(t)}
                      />
                    </Konfirmasi>
                  </div>
                </div>
              </div>
            ))
          )}
          <div className="grid gap-3 md:grid-cols-3">
            <KolomForm id="tpl-1" label="Nama template">
              <Masukan value={nama} onChange={(e) => setNama(e.target.value)} placeholder="sapaan_kembali" />
            </KolomForm>
            <KolomForm id="tpl-2" label="Bahasa">
              <Masukan value={bahasa} onChange={(e) => setBahasa(e.target.value)} placeholder="id" />
            </KolomForm>
            <KolomForm id="tpl-3" label="Isi">
              <Masukan value={isi} onChange={(e) => setIsi(e.target.value)} placeholder="Halo kak, terima kasih sudah menghubungi kami…" />
            </KolomForm>
          </div>
          <div className="flex gap-2">
            <Tombol onClick={() => void simpan()} disabled={sibuk || !nama.trim() || !isi.trim()}>
              {editId ? <Save className="mr-1 h-4 w-4" /> : <Plus className="mr-1 h-4 w-4" />}
              {editId ? 'Simpan perubahan' : 'Tambah template'}
            </Tombol>
            {editId ? (
              <Tombol varian="garis" onClick={batalEdit} disabled={sibuk}>
                <X className="mr-1 h-4 w-4" /> Batal
              </Tombol>
            ) : null}
          </div>
        </IsiKartu>
      </Kartu>
    </div>
  )
}
