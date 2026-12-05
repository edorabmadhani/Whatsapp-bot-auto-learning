import { Ellipsis, FileText, Pencil, RefreshCw, RotateCcw, Sparkles, Trash2, Upload } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import { toast } from 'sonner'
import { KolomForm } from '@/components/form/kolom'
import { IsiKonfirmasi, KeadaanKosong, Konfirmasi } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Sakelar } from '@/components/ui/kendali'
import {
  Dialog,
  Dropdown,
  IsiDialog,
  IsiDropdown,
  ItemDropdown,
  KakiDialog,
  PemisahDropdown,
  PemicuDropdown,
  TutupDialog,
} from '@/components/ui/lapisan'
import { Lencana, type WarnaLencana } from '@/components/ui/lencana'
import { Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import { formatUkuranBerkas } from '@/lib/format'
import { cn } from '@/lib/utils'
import { type Daftar, type Dokumen, type PotonganDokumen, minta } from '@/lib/ultiwa-api'

const MAKS_BERKAS = 10 * 1024 * 1024
const TERIMA = '.pdf,.docx,.txt,.md,.csv'

function warnaStatus(status: Dokumen['status']): WarnaLencana {
  if (status === 'siap') return 'success'
  if (status === 'gagal') return 'danger'
  return 'warning'
}

type JenisKonfirmasi = 'hapus' | 'nonaktif'

export function TabDokumen({ usahaId }: { usahaId: number | null }) {
  const [daftar, setDaftar] = useState<Dokumen[]>([])
  const [sibuk, setSibuk] = useState(false)
  const [seret, setSeret] = useState(false)
  const [potonganUntuk, setPotonganUntuk] = useState<Dokumen | null>(null)
  const [potongan, setPotongan] = useState<PotonganDokumen[]>([])
  const [muatPotongan, setMuatPotongan] = useState(false)
  const [konfirmasi, setKonfirmasi] = useState<{ dok: Dokumen; jenis: JenisKonfirmasi } | null>(null)
  const [gantiNama, setGantiNama] = useState<Dokumen | null>(null)
  const [namaBaru, setNamaBaru] = useState('')
  const [ekstrakUntuk, setEkstrakUntuk] = useState<Dokumen | null>(null)
  const [fokusEkstrak, setFokusEkstrak] = useState('')
  const unggahRef = useRef<HTMLInputElement>(null)
  const gantiRef = useRef<HTMLInputElement>(null)
  const gantiTarget = useRef<Dokumen | null>(null)

  const muat = useCallback(
    async (senyap = false) => {
      if (!usahaId) {
        setDaftar([])
        return
      }
      try {
        const d = await minta<Daftar<Dokumen>>(
          `/api/dokumen?usaha_id=${usahaId}&termasuk_nonaktif=1&per_halaman=100`,
        )
        setDaftar(d.items)
      } catch (e) {
        if (!senyap) toast.error(e instanceof Error ? e.message : 'Dokumen tidak bisa dimuat')
      }
    },
    [usahaId],
  )

  useEffect(() => {
    void muat()
  }, [muat])

  // Selama ada dokumen antre/memproses, segarkan daftar tiap ±3 detik.
  const adaProses = daftar.some((d) => d.status === 'antre' || d.status === 'memproses')
  useEffect(() => {
    if (!adaProses) return
    const id = setInterval(() => void muat(true), 3000)
    return () => clearInterval(id)
  }, [adaProses, muat])

  async function unggah(berkas: File) {
    if (!usahaId) return
    if (berkas.size > MAKS_BERKAS) {
      toast.error('Ukuran berkas melebihi batas 10 MB.')
      return
    }
    setSibuk(true)
    try {
      const fd = new FormData()
      fd.append('usaha_id', String(usahaId))
      fd.append('berkas', berkas)
      await minta<Dokumen>('/api/dokumen', { method: 'POST', body: fd })
      toast.success('Dokumen diunggah dan sedang diproses.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal mengunggah dokumen')
    } finally {
      setSibuk(false)
    }
  }

  async function gantiBerkas(berkas: File) {
    const dok = gantiTarget.current
    if (!dok) return
    if (berkas.size > MAKS_BERKAS) {
      toast.error('Ukuran berkas melebihi batas 10 MB.')
      return
    }
    setSibuk(true)
    try {
      const fd = new FormData()
      fd.append('berkas', berkas)
      await minta<Dokumen>(`/api/dokumen/${dok.id}/ganti-berkas`, { method: 'POST', body: fd })
      toast.success('Berkas diganti dan diproses ulang.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal mengganti berkas')
    } finally {
      setSibuk(false)
      gantiTarget.current = null
    }
  }

  /** Proses ulang berkas tersimpan (untuk dokumen gagal) tanpa unggah ulang. */
  async function prosesUlang(dok: Dokumen) {
    setSibuk(true)
    try {
      await minta<Dokumen>(`/api/dokumen/${dok.id}/proses-ulang`, { method: 'POST' })
      toast.success('Dokumen diproses ulang.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal memproses ulang dokumen')
    } finally {
      setSibuk(false)
    }
  }

  /** Nonaktifkan/Aktifkan: PATCH aktif — dokumen & potongannya tetap tersimpan. */
  async function alihAktif(dok: Dokumen, aktif: boolean) {
    setSibuk(true)
    try {
      await minta(`/api/dokumen/${dok.id}`, { method: 'PATCH', body: JSON.stringify({ aktif }) })
      toast.success(aktif ? 'Dokumen diaktifkan.' : 'Dokumen dinonaktifkan.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal mengubah status dokumen')
    } finally {
      setSibuk(false)
    }
  }

  /** Hapus: DELETE — dokumen hilang permanen dari server. */
  async function hapus(dok: Dokumen) {
    setSibuk(true)
    try {
      await minta(`/api/dokumen/${dok.id}`, { method: 'DELETE' })
      toast.success('Dokumen dihapus permanen.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menghapus dokumen')
    } finally {
      setSibuk(false)
    }
  }

  async function jalankanEkstrak() {
    if (!ekstrakUntuk) return
    setSibuk(true)
    try {
      await minta<{ status: string }>(`/api/dokumen/${ekstrakUntuk.id}/ekstrak-sumber`, {
        method: 'POST',
        body: JSON.stringify({ fokus: fokusEkstrak.trim() || null }),
      })
      // Ekstraksi berjalan sebagai pekerjaan latar di server (respons
      // 202) — usulan muncul di antrean begitu AI selesai membaca.
      toast.success(
        'Ekstraksi dimulai — usulan fakta akan muncul di antrean “Usulan Ekstrak” tab Sumber Data sebentar lagi.',
      )
      setEkstrakUntuk(null)
      setFokusEkstrak('')
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Ekstraksi gagal')
    } finally {
      setSibuk(false)
    }
  }

  async function simpanNama() {
    if (!gantiNama || !namaBaru.trim()) return
    setSibuk(true)
    try {
      await minta(`/api/dokumen/${gantiNama.id}`, {
        method: 'PATCH',
        body: JSON.stringify({ nama: namaBaru.trim() }),
      })
      toast.success('Nama dokumen diperbarui.')
      setGantiNama(null)
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal mengubah nama dokumen')
    } finally {
      setSibuk(false)
    }
  }

  async function bukaPotongan(dok: Dokumen) {
    setPotonganUntuk(dok)
    setPotongan([])
    setMuatPotongan(true)
    try {
      const d = await minta<Daftar<PotonganDokumen>>(`/api/dokumen/${dok.id}/potongan?per_halaman=100`)
      setPotongan(d.items)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Potongan tidak bisa dimuat')
    } finally {
      setMuatPotongan(false)
    }
  }

  function jalankanKonfirmasi() {
    if (!konfirmasi) return
    const { dok, jenis } = konfirmasi
    setKonfirmasi(null)
    if (jenis === 'hapus') void hapus(dok)
    else void alihAktif(dok, false)
  }

  return (
    <Kartu>
      <KepalaKartu>
        <JudulKartu>
          <FileText className="mr-2 inline h-5 w-5" /> Dokumen
        </JudulKartu>
        <DeskripsiKartu>
          Dokumen usaha dipecah menjadi potongan teks yang menjadi bahan pengetahuan auto-reply. Format yang
          didukung: PDF, DOCX, TXT, MD, CSV — maks 10 MB/berkas.
        </DeskripsiKartu>
      </KepalaKartu>
      <IsiKartu className="space-y-4">
        <div
          role="button"
          tabIndex={0}
          aria-label="Zona unggah dokumen"
          onDragOver={(e) => {
            e.preventDefault()
            setSeret(true)
          }}
          onDragLeave={() => setSeret(false)}
          onDrop={(e) => {
            e.preventDefault()
            setSeret(false)
            const berkas = e.dataTransfer.files?.[0]
            if (berkas) void unggah(berkas)
          }}
          onClick={() => unggahRef.current?.click()}
          onKeyDown={(e) => {
            if (e.key === 'Enter' || e.key === ' ') {
              e.preventDefault()
              unggahRef.current?.click()
            }
          }}
          className={cn(
            'flex cursor-pointer flex-col items-center justify-center gap-2 rounded-lg border border-dashed px-6 py-8 text-center transition-colors',
            seret ? 'border-primary bg-primary-soft/40' : 'border-border hover:bg-muted/40',
          )}
        >
          <Upload className="size-6 text-muted-foreground" aria-hidden />
          <p className="text-sm text-muted-foreground">
            Tarik &amp; letakkan berkas di sini, atau klik untuk memilih.
          </p>
          <Tombol
            type="button"
            ukuran="sm"
            varian="garis"
            disabled={sibuk || !usahaId}
            onClick={(e) => {
              e.stopPropagation()
              unggahRef.current?.click()
            }}
          >
            <Upload /> Unggah dokumen
          </Tombol>
          <p className="text-xs text-muted-foreground">.pdf, .docx, .txt, .md, .csv · maks 10 MB/berkas</p>
          <input
            ref={unggahRef}
            type="file"
            accept={TERIMA}
            className="hidden"
            aria-label="Pilih berkas dokumen"
            onChange={(e) => {
              const berkas = e.target.files?.[0]
              e.target.value = ''
              if (berkas) void unggah(berkas)
            }}
          />
        </div>

        {daftar.length === 0 ? (
          <KeadaanKosong
            judul="Belum ada dokumen"
            deskripsi="Unggah dokumen pertama usaha ini lewat zona unggah di atas."
            ikon={FileText}
          />
        ) : (
          <ul className="divide-y">
            {daftar.map((d) => (
              <li key={d.id} className="flex flex-wrap items-start justify-between gap-3 py-3">
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-medium [overflow-wrap:anywhere]">{d.nama}</span>
                    <Lencana warna="netral" ukuran="sm">
                      {d.tipe.toUpperCase()}
                    </Lencana>
                    <Lencana warna={warnaStatus(d.status)} ukuran="sm">
                      {d.status}
                    </Lencana>
                    {!d.aktif ? (
                      <Lencana warna="netral" ukuran="sm">
                        nonaktif
                      </Lencana>
                    ) : null}
                  </div>
                  <p className="mt-0.5 truncate text-xs text-muted-foreground" title={d.nama_file}>{d.nama_file}</p>
                  <p className="mt-0.5 text-xs text-muted-foreground">
                    {formatUkuranBerkas(d.ukuran)} · {d.jumlah_potongan} potongan
                  </p>
                  {d.status === 'gagal' && d.alasan_gagal ? (
                    <p className="mt-0.5 text-xs text-danger-kuat">Gagal: {d.alasan_gagal}</p>
                  ) : null}
                </div>
                <div className="flex shrink-0 items-center gap-2">
                  <Tombol
                    ukuran="sm"
                    varian="garis"
                    disabled={sibuk || d.jumlah_potongan === 0}
                    onClick={() => void bukaPotongan(d)}
                  >
                    Lihat potongan
                  </Tombol>
                  <Sakelar
                    checked={d.aktif}
                    disabled={sibuk}
                    aria-label={`Aktifkan/nonaktifkan dokumen ${d.nama}`}
                    onCheckedChange={(v) => {
                      if (!v) setKonfirmasi({ dok: d, jenis: 'nonaktif' })
                      else void alihAktif(d, true)
                    }}
                  />
                  <Dropdown>
                    <PemicuDropdown asChild>
                      <Tombol
                        varian="hantu"
                        ukuran="ikon-sm"
                        aria-label={`Aksi lain untuk dokumen ${d.nama}`}
                        disabled={sibuk}
                      >
                        <Ellipsis />
                      </Tombol>
                    </PemicuDropdown>
                    <IsiDropdown align="end">
                      <ItemDropdown
                        onSelect={() => {
                          setNamaBaru(d.nama)
                          setGantiNama(d)
                        }}
                      >
                        <Pencil /> Ubah nama
                      </ItemDropdown>
                      {d.status === 'gagal' ? (
                        <ItemDropdown onSelect={() => void prosesUlang(d)}>
                          <RotateCcw /> Proses ulang
                        </ItemDropdown>
                      ) : null}
                      <ItemDropdown
                        onSelect={() => {
                          gantiTarget.current = d
                          gantiRef.current?.click()
                        }}
                      >
                        <RefreshCw /> Ganti berkas
                      </ItemDropdown>
                      <ItemDropdown
                        disabled={d.status !== 'siap'}
                        onSelect={() => {
                          setFokusEkstrak('')
                          setEkstrakUntuk(d)
                        }}
                      >
                        <Sparkles /> Ekstrak Sumber Data
                      </ItemDropdown>
                      <PemisahDropdown />
                      <ItemDropdown bahaya onSelect={() => setKonfirmasi({ dok: d, jenis: 'hapus' })}>
                        <Trash2 /> Hapus
                      </ItemDropdown>
                    </IsiDropdown>
                  </Dropdown>
                </div>
              </li>
            ))}
          </ul>
        )}
        <input
          ref={gantiRef}
          type="file"
          accept={TERIMA}
          className="hidden"
          aria-label="Pilih berkas pengganti"
          onChange={(e) => {
            const berkas = e.target.files?.[0]
            e.target.value = ''
            if (berkas) void gantiBerkas(berkas)
          }}
        />
      </IsiKartu>

      {/* Dialog potongan dokumen */}
      <Dialog open={potonganUntuk !== null} onOpenChange={(buka) => { if (!buka) setPotonganUntuk(null) }}>
        <IsiDialog
          judul="Potongan Dokumen"
          deskripsi="Potongan teks hasil pemecahan dokumen, sesuai urutan bacanya."
          lebar="lg"
        >
          <p className="truncate text-sm font-medium" title={potonganUntuk?.nama}>
            {potonganUntuk?.nama}
          </p>
          {muatPotongan ? (
            <p className="text-sm text-muted-foreground">Memuat potongan…</p>
          ) : potongan.length === 0 ? (
            <p className="text-sm text-muted-foreground">Dokumen ini belum mempunyai potongan.</p>
          ) : (
            <div className="max-h-[60vh] space-y-3 overflow-y-auto pr-1">
              {potongan.map((p) => (
                <div key={p.id} className="rounded-lg border p-3">
                  <p className="text-xs font-semibold text-muted-foreground">
                    Potongan {p.urutan}
                    {p.judul_seksi ? ` · ${p.judul_seksi}` : ''}
                  </p>
                  <p className="mt-1 whitespace-pre-wrap text-sm">{p.isi}</p>
                </div>
              ))}
            </div>
          )}
        </IsiDialog>
      </Dialog>

      {/* Dialog ekstrak sumber data */}
      <Dialog open={ekstrakUntuk !== null} onOpenChange={(buka) => { if (!buka) setEkstrakUntuk(null) }}>
        <IsiDialog
          judul="Ekstrak Sumber Data"
          deskripsi="AI membaca dokumen ini dan mengusulkan fakta atomik (tanggal, lokasi, kuota, harga, …) ke antrean Usulan Ekstrak di tab Sumber Data. Tidak ada yang menjadi resmi sebelum kamu menyetujuinya di sana."
        >
          {/* Nama dokumen di baris sendiri: terpotong elipsis, nama
              penuh di atribut title — judul dialog tetap pendek. */}
          <p className="-mt-2 truncate text-sm font-medium" title={ekstrakUntuk?.nama}>
            {ekstrakUntuk?.nama}
          </p>
          <KolomForm id="dokumen-fokus-ekstrak" label="Fokus ekstraksi (opsional)">
            <Masukan
              id="dokumen-fokus-ekstrak"
              value={fokusEkstrak}
              onChange={(e) => setFokusEkstrak(e.target.value)}
              placeholder="mis. ambil tanggal, lokasi, jam, dan kuota acara"
            />
          </KolomForm>
          <KakiDialog>
            <TutupDialog asChild>
              <Tombol varian="garis">Batal</Tombol>
            </TutupDialog>
            <Tombol onClick={() => void jalankanEkstrak()} disabled={sibuk}>
              <Sparkles className="mr-1 h-4 w-4" /> Ekstrak sekarang
            </Tombol>
          </KakiDialog>
        </IsiDialog>
      </Dialog>

      {/* Dialog ubah nama */}
      <Dialog open={gantiNama !== null} onOpenChange={(buka) => { if (!buka) setGantiNama(null) }}>
        <IsiDialog judul="Ubah nama dokumen" deskripsi="Nama tampil dokumen; nama berkas asli tidak berubah.">
          <KolomForm id="dokumen-nama-baru" label="Nama dokumen">
            <Masukan
              id="dokumen-nama-baru"
              value={namaBaru}
              onChange={(e) => setNamaBaru(e.target.value)}
              placeholder="mis. Daftar Harga 2026"
            />
          </KolomForm>
          <KakiDialog>
            <TutupDialog asChild>
              <Tombol varian="garis">Batal</Tombol>
            </TutupDialog>
            <Tombol onClick={() => void simpanNama()} disabled={sibuk || !namaBaru.trim()}>
              Simpan
            </Tombol>
          </KakiDialog>
        </IsiDialog>
      </Dialog>

      {/* Satu dialog konfirmasi bersama untuk aksi dari sakelar & menu ⋯ */}
      <Konfirmasi open={konfirmasi !== null} onOpenChange={(buka) => { if (!buka) setKonfirmasi(null) }}>
        {konfirmasi?.jenis === 'hapus' ? (
          <IsiKonfirmasi
            judul={`Hapus dokumen "${konfirmasi.dok.nama}" secara permanen?`}
            deskripsi="Dokumen beserta seluruh potongannya DIHAPUS PERMANEN dari server dan tidak bisa dikembalikan. Untuk berhenti sementara, pakai Nonaktifkan."
            labelLanjut="Hapus"
            onLanjut={jalankanKonfirmasi}
          />
        ) : konfirmasi?.jenis === 'nonaktif' ? (
          <IsiKonfirmasi
            judul={`Nonaktifkan dokumen "${konfirmasi.dok.nama}"?`}
            deskripsi="Potongan dokumen ini tidak lagi dipakai auto-reply. Dokumen tetap tersimpan — aktifkan lagi kapan saja dari halaman ini."
            labelLanjut="Nonaktifkan"
            onLanjut={jalankanKonfirmasi}
          />
        ) : null}
      </Konfirmasi>
    </Kartu>
  )
}
