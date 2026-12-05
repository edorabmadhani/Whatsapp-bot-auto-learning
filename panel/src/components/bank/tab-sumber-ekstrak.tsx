import { Check, Pencil, Power, PowerOff, Sparkles, Trash2, TriangleAlert, X } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KolomForm } from '@/components/form/kolom'
import { IsiKonfirmasi, KeadaanKosong, Konfirmasi, PemicuKonfirmasi } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Dialog, IsiDialog, KakiDialog, TutupDialog } from '@/components/ui/lapisan'
import { Lencana } from '@/components/ui/lencana'
import { Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import { type Daftar, type FaktaSumberData, type UsulanSumberData, minta } from '@/lib/ultiwa-api'

/**
 * Usulan Ekstrak + Fakta dari Dokumen: antrean persetujuan fakta hasil
 * ekstrak AI dari dokumen, dan daftar fakta resmi (placeholder) yang
 * lahir darinya. Menempel di tab Sumber Data halaman Bank.
 */
export function TabSumberEkstrak({ usahaId }: { usahaId: number | null }) {
  const [usulan, setUsulan] = useState<UsulanSumberData[]>([])
  const [fakta, setFakta] = useState<FaktaSumberData[]>([])
  const [sibuk, setSibuk] = useState(false)
  const [editUsulan, setEditUsulan] = useState<number | null>(null)
  const [drafKunci, setDrafKunci] = useState('')
  const [drafLabel, setDrafLabel] = useState('')
  const [drafNilai, setDrafNilai] = useState('')
  const [editFakta, setEditFakta] = useState<number | null>(null)
  const [drafNilaiFakta, setDrafNilaiFakta] = useState('')
  const [konflik, setKonflik] = useState<{ usulan: UsulanSumberData; faktaAda: FaktaSumberData } | null>(null)
  const [kunciBaru, setKunciBaru] = useState('')

  const muat = useCallback(async () => {
    if (!usahaId) {
      setUsulan([])
      setFakta([])
      return
    }
    try {
      const [u, f] = await Promise.all([
        minta<Daftar<UsulanSumberData>>(
          `/api/usulan-sumber-data?usaha_id=${usahaId}&status=menunggu&per_halaman=100`,
        ),
        minta<Daftar<FaktaSumberData>>(`/api/fakta-sumber-data?usaha_id=${usahaId}&per_halaman=100`),
      ])
      setUsulan(u.items)
      setFakta(f.items)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Usulan ekstrak tidak bisa dimuat')
    }
  }, [usahaId])

  useEffect(() => {
    void muat()
  }, [muat])

  async function kirimSetujui(u: UsulanSumberData, isi?: Record<string, unknown>) {
    setSibuk(true)
    try {
      await minta(`/api/usulan-sumber-data/${u.id}/setujui`, {
        method: 'POST',
        body: JSON.stringify(isi ?? {}),
      })
      toast.success(`Fakta "${u.kunci}" disetujui dan aktif sebagai placeholder.`)
      setKonflik(null)
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menyetujui usulan')
    } finally {
      setSibuk(false)
    }
  }

  function setujui(u: UsulanSumberData) {
    const tabrakan = fakta.find((f) => f.kunci === u.kunci)
    if (tabrakan) {
      setKunciBaru(`${u.kunci}_baru`)
      setKonflik({ usulan: u, faktaAda: tabrakan })
      return
    }
    void kirimSetujui(u)
  }

  async function tolak(u: UsulanSumberData) {
    setSibuk(true)
    try {
      await minta(`/api/usulan-sumber-data/${u.id}/tolak`, { method: 'POST', body: JSON.stringify({}) })
      toast.success('Usulan ditolak.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menolak usulan')
    } finally {
      setSibuk(false)
    }
  }

  async function simpanEditUsulan(u: UsulanSumberData) {
    setSibuk(true)
    try {
      await minta(`/api/usulan-sumber-data/${u.id}`, {
        method: 'PATCH',
        body: JSON.stringify({ kunci: drafKunci, label: drafLabel, nilai: drafNilai }),
      })
      toast.success('Usulan diperbarui.')
      setEditUsulan(null)
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal mengubah usulan')
    } finally {
      setSibuk(false)
    }
  }

  async function ubahFakta(f: FaktaSumberData, isi: Record<string, unknown>, pesan: string) {
    setSibuk(true)
    try {
      await minta(`/api/fakta-sumber-data/${f.id}`, { method: 'PATCH', body: JSON.stringify(isi) })
      toast.success(pesan)
      setEditFakta(null)
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal mengubah fakta')
    } finally {
      setSibuk(false)
    }
  }

  async function hapusFakta(f: FaktaSumberData) {
    setSibuk(true)
    try {
      await minta(`/api/fakta-sumber-data/${f.id}`, { method: 'DELETE' })
      toast.success('Fakta dihapus permanen.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menghapus fakta')
    } finally {
      setSibuk(false)
    }
  }

  return (
    <div className="mt-6 space-y-6">
      <Kartu>
        <KepalaKartu>
          <JudulKartu>
            <Sparkles className="mr-2 inline h-5 w-5" /> Usulan Ekstrak
          </JudulKartu>
          <DeskripsiKartu>
            Fakta yang diusulkan AI dari dokumen (menu ⋯ dokumen → Ekstrak Sumber Data). Tidak ada yang menjadi
            resmi sebelum disetujui di sini. Kutipan sumber ditampilkan agar bisa diverifikasi ke dokumen aslinya.
          </DeskripsiKartu>
        </KepalaKartu>
        <IsiKartu className="space-y-4">
          {usulan.length === 0 ? (
            <KeadaanKosong
              judul="Belum ada usulan menunggu"
              deskripsi="Jalankan Ekstrak Sumber Data dari tab Dokumen untuk mengisi antrean ini."
            />
          ) : (
            usulan.map((u) => (
              <div key={u.id} className="rounded-lg border p-3">
                <div className="flex flex-wrap items-center gap-2">
                  <code className="rounded bg-muted px-1.5 py-0.5 font-mono text-sm">{`{{${u.kunci}}}`}</code>
                  <span className="font-medium">{u.label}</span>
                  {u.kutipan_valid ? (
                    <Lencana warna="success" ukuran="sm">
                      kutipan terverifikasi
                    </Lencana>
                  ) : (
                    <Lencana warna="danger" ukuran="sm">
                      kutipan tidak ditemukan di dokumen — periksa manual
                    </Lencana>
                  )}
                </div>
                {editUsulan === u.id ? (
                  <div className="mt-3 grid gap-3 md:grid-cols-3">
                    <KolomForm id={`usulan-kunci-${u.id}`} label="Kunci">
                      <Masukan value={drafKunci} onChange={(e) => setDrafKunci(e.target.value)} />
                    </KolomForm>
                    <KolomForm id={`usulan-label-${u.id}`} label="Label">
                      <Masukan value={drafLabel} onChange={(e) => setDrafLabel(e.target.value)} />
                    </KolomForm>
                    <KolomForm id={`usulan-nilai-${u.id}`} label="Nilai">
                      <Masukan value={drafNilai} onChange={(e) => setDrafNilai(e.target.value)} />
                    </KolomForm>
                    <div className="flex gap-2">
                      <Tombol ukuran="sm" disabled={sibuk} onClick={() => void simpanEditUsulan(u)}>
                        Simpan
                      </Tombol>
                      <Tombol ukuran="sm" varian="garis" disabled={sibuk} onClick={() => setEditUsulan(null)}>
                        Batal
                      </Tombol>
                    </div>
                  </div>
                ) : (
                  <>
                    <div className="mt-1 text-sm">
                      Nilai: <span className="font-medium">{u.nilai}</span>
                    </div>
                    <blockquote className="mt-2 border-l-2 pl-3 text-sm text-muted-foreground">
                      “{u.kutipan_sumber}”
                    </blockquote>
                    <div className="mt-1 text-xs text-muted-foreground [overflow-wrap:anywhere]">
                      dari dokumen: {u.nama_dokumen ?? '—'}
                      {u.fokus ? ` · fokus: ${u.fokus}` : ''}
                    </div>
                    <div className="mt-3 flex flex-wrap gap-2">
                      <Tombol ukuran="sm" disabled={sibuk} onClick={() => setujui(u)}>
                        <Check className="mr-1 h-4 w-4" /> Setujui
                      </Tombol>
                      <Tombol
                        ukuran="sm"
                        varian="garis"
                        disabled={sibuk}
                        onClick={() => {
                          setDrafKunci(u.kunci)
                          setDrafLabel(u.label)
                          setDrafNilai(u.nilai)
                          setEditUsulan(u.id)
                        }}
                      >
                        <Pencil className="mr-1 h-4 w-4" /> Edit
                      </Tombol>
                      <Konfirmasi>
                        <PemicuKonfirmasi asChild>
                          <Tombol ukuran="sm" varian="garis" disabled={sibuk}>
                            <X className="mr-1 h-4 w-4" /> Tolak
                          </Tombol>
                        </PemicuKonfirmasi>
                        <IsiKonfirmasi
                          judul={`Tolak usulan "${u.kunci}"?`}
                          deskripsi="Usulan ditandai ditolak dan keluar dari antrean. Dokumen sumbernya tidak terpengaruh."
                          labelLanjut="Tolak"
                          onLanjut={() => void tolak(u)}
                        />
                      </Konfirmasi>
                    </div>
                  </>
                )}
              </div>
            ))
          )}
        </IsiKartu>
      </Kartu>

      <Kartu>
        <KepalaKartu>
          <JudulKartu>Fakta dari Dokumen</JudulKartu>
          <DeskripsiKartu>
            Fakta resmi hasil persetujuan — mengisi placeholder {'{{kunci}}'} di bank jawaban &amp; template lewat
            sumber internal “Fakta dari Dokumen”. Badge “perlu ditinjau” muncul bila kutipan sumbernya hilang
            sesudah dokumen diproses ulang atau dihapus; nilainya tidak pernah berubah diam-diam.
          </DeskripsiKartu>
        </KepalaKartu>
        <IsiKartu className="space-y-4">
          {fakta.length === 0 ? (
            <KeadaanKosong
              judul="Belum ada fakta dari dokumen"
              deskripsi="Setujui usulan ekstrak di atas untuk membuat fakta pertama."
            />
          ) : (
            fakta.map((f) => (
              <div key={f.id} className="rounded-lg border p-3">
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <code className="rounded bg-muted px-1.5 py-0.5 font-mono text-sm">{`{{${f.kunci}}}`}</code>
                      <span className="font-medium">{f.label}</span>
                      {f.perlu_ditinjau ? (
                        <Lencana warna="warning" ukuran="sm">
                          <TriangleAlert className="mr-1 h-3 w-3" /> perlu ditinjau
                        </Lencana>
                      ) : null}
                      {!f.aktif ? (
                        <Lencana warna="netral" ukuran="sm">
                          nonaktif
                        </Lencana>
                      ) : null}
                    </div>
                    {editFakta === f.id ? (
                      <div className="mt-2 flex flex-wrap items-center gap-2">
                        <Masukan
                          className="max-w-xs"
                          value={drafNilaiFakta}
                          onChange={(e) => setDrafNilaiFakta(e.target.value)}
                          aria-label={`Nilai baru untuk ${f.kunci}`}
                        />
                        <Tombol
                          ukuran="sm"
                          disabled={sibuk || !drafNilaiFakta.trim()}
                          onClick={() => void ubahFakta(f, { nilai: drafNilaiFakta }, 'Nilai fakta diperbarui.')}
                        >
                          Simpan
                        </Tombol>
                        <Tombol ukuran="sm" varian="garis" disabled={sibuk} onClick={() => setEditFakta(null)}>
                          Batal
                        </Tombol>
                      </div>
                    ) : (
                      <div className="mt-1 text-sm">
                        Nilai: <span className="font-medium">{f.nilai}</span>
                      </div>
                    )}
                    <div className="mt-1 text-xs text-muted-foreground [overflow-wrap:anywhere]">
                      dari dokumen: {f.nama_dokumen ?? '— (dokumen sudah dihapus)'}
                    </div>
                    {f.kutipan_sumber ? (
                      <blockquote className="mt-1 border-l-2 pl-3 text-xs text-muted-foreground">
                        “{f.kutipan_sumber}”
                      </blockquote>
                    ) : null}
                  </div>
                  <div className="flex shrink-0 gap-1">
                    {f.perlu_ditinjau ? (
                      <Tombol
                        ukuran="sm"
                        varian="garis"
                        disabled={sibuk}
                        onClick={() => void ubahFakta(f, { perlu_ditinjau: false }, 'Ditandai sudah ditinjau.')}
                      >
                        <Check className="mr-1 h-4 w-4" /> Tandai sudah ditinjau
                      </Tombol>
                    ) : null}
                    <Tombol
                      ukuran="sm"
                      varian="garis"
                      disabled={sibuk}
                      aria-label={`Edit nilai fakta ${f.kunci}`}
                      onClick={() => {
                        setDrafNilaiFakta(f.nilai)
                        setEditFakta(f.id)
                      }}
                    >
                      <Pencil className="h-4 w-4" />
                    </Tombol>
                    {f.aktif ? (
                      <Tombol
                        ukuran="sm"
                        varian="garis"
                        disabled={sibuk}
                        aria-label={`Nonaktifkan fakta ${f.kunci}`}
                        onClick={() => void ubahFakta(f, { aktif: false }, 'Fakta dinonaktifkan.')}
                      >
                        <PowerOff className="h-4 w-4" />
                      </Tombol>
                    ) : (
                      <Tombol
                        ukuran="sm"
                        varian="garis"
                        disabled={sibuk}
                        aria-label={`Aktifkan fakta ${f.kunci}`}
                        onClick={() => void ubahFakta(f, { aktif: true }, 'Fakta diaktifkan.')}
                      >
                        <Power className="h-4 w-4" />
                      </Tombol>
                    )}
                    <Konfirmasi>
                      <PemicuKonfirmasi asChild>
                        <Tombol ukuran="sm" varian="bahaya" disabled={sibuk} aria-label={`Hapus fakta ${f.kunci}`}>
                          <Trash2 className="h-4 w-4" />
                        </Tombol>
                      </PemicuKonfirmasi>
                      <IsiKonfirmasi
                        judul={`Hapus fakta "${f.kunci}" secara permanen?`}
                        deskripsi="Fakta DIHAPUS PERMANEN. Placeholder dengan kunci ini tidak lagi terisi dari dokumen. Untuk berhenti sementara, pakai Nonaktifkan."
                        labelLanjut="Hapus"
                        onLanjut={() => void hapusFakta(f)}
                      />
                    </Konfirmasi>
                  </div>
                </div>
              </div>
            ))
          )}
        </IsiKartu>
      </Kartu>

      {/* Dialog konflik kunci saat menyetujui */}
      <Dialog open={konflik !== null} onOpenChange={(buka) => { if (!buka) setKonflik(null) }}>
        <IsiDialog
          judul={`Kunci "${konflik?.usulan.kunci}" sudah dipakai`}
          deskripsi="Fakta resmi dengan kunci ini sudah ada. Pilih bagaimana usulan baru ini diperlakukan — tidak ada yang ditimpa diam-diam."
          lebar="lg"
        >
          {konflik ? (
            <div className="space-y-4">
              <div className="grid gap-3 md:grid-cols-2">
                <div className="rounded-lg border p-3">
                  <p className="text-xs font-semibold text-muted-foreground">Nilai saat ini</p>
                  <p className="mt-1 font-medium">{konflik.faktaAda.nilai}</p>
                  <p className="mt-1 text-xs text-muted-foreground [overflow-wrap:anywhere]">
                    dari dokumen: {konflik.faktaAda.nama_dokumen ?? '—'}
                  </p>
                </div>
                <div className="rounded-lg border p-3">
                  <p className="text-xs font-semibold text-muted-foreground">Nilai usulan baru</p>
                  <p className="mt-1 font-medium">{konflik.usulan.nilai}</p>
                  <p className="mt-1 text-xs text-muted-foreground [overflow-wrap:anywhere]">
                    dari dokumen: {konflik.usulan.nama_dokumen ?? '—'}
                  </p>
                </div>
              </div>
              <KolomForm id="konflik-kunci-baru" label="Kunci baru (bila memilih simpan sebagai fakta terpisah)">
                <Masukan
                  id="konflik-kunci-baru"
                  value={kunciBaru}
                  onChange={(e) => setKunciBaru(e.target.value)}
                  placeholder="mis. kuota_peserta_2027"
                />
              </KolomForm>
              <KakiDialog>
                <TutupDialog asChild>
                  <Tombol varian="garis" disabled={sibuk}>
                    Batal
                  </Tombol>
                </TutupDialog>
                <Tombol
                  varian="garis"
                  disabled={sibuk || !kunciBaru.trim()}
                  onClick={() =>
                    void kirimSetujui(konflik.usulan, { konflik: 'nama_baru', kunci_baru: kunciBaru.trim() })
                  }
                >
                  Simpan dengan kunci baru
                </Tombol>
                <Tombol
                  disabled={sibuk}
                  onClick={() => void kirimSetujui(konflik.usulan, { konflik: 'ganti' })}
                >
                  Ganti nilai lama
                </Tombol>
              </KakiDialog>
            </div>
          ) : null}
        </IsiDialog>
      </Dialog>
    </div>
  )
}
