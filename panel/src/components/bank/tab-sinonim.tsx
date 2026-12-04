import { BookMarked, Ellipsis, Languages, Pencil, Plus, Search, Sparkles, Trash2 } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KolomForm } from '@/components/form/kolom'
import { IsiKonfirmasi, KeadaanKosong, Konfirmasi } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { KotakCentang, Sakelar } from '@/components/ui/kendali'
import { Dropdown, IsiDropdown, ItemDropdown, PemicuDropdown } from '@/components/ui/lapisan'
import { Lencana, type WarnaLencana } from '@/components/ui/lencana'
import { AreaTeks, Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import {
  type Daftar,
  type GrupSinonim,
  type KandidatSinonim,
  type KataKosakata,
  type TakTerjawab,
  type UsulanSinonim,
  formatWaktu,
  minta,
} from '@/lib/ultiwa-api'

/** Textarea satu kata per baris (koma juga diterima) → daftar kata bersih. */
function teksKeDaftar(teks: string): string[] {
  return teks
    .split(/[\n,]/)
    .map((k) => k.trim())
    .filter(Boolean)
}

function warnaSumber(sumber: string): WarnaLencana {
  if (sumber === 'usaha') return 'primary'
  if (sumber === 'dokumen') return 'info'
  if (sumber === 'ai') return 'secondary'
  return 'netral'
}

type AksiTakTerjawab = 'grup_baru' | 'petakan' | 'bank'

export function TabSinonim({ usahaId }: { usahaId: number | null }) {
  const [grup, setGrup] = useState<GrupSinonim[]>([])
  const [sibuk, setSibuk] = useState(false)
  // Formulir tambah grup
  const [labelBaru, setLabelBaru] = useState('')
  const [kataBaru, setKataBaru] = useState('')
  const [typoBaru, setTypoBaru] = useState('')
  const [tampilTypoBaru, setTampilTypoBaru] = useState(false)
  // Edit grup (pola Edit: hanya satu baris masuk mode edit)
  const [editId, setEditId] = useState<number | null>(null)
  const [editLabel, setEditLabel] = useState('')
  const [editKata, setEditKata] = useState('')
  const [editTypo, setEditTypo] = useState('')
  const [konfirmasi, setKonfirmasi] = useState<{ grup: GrupSinonim; jenis: 'hapus' | 'nonaktif' } | null>(null)
  // Cari sinonim
  const [kataCari, setKataCari] = useState('')
  const [pakaiAi, setPakaiAi] = useState(false)
  const [kandidat, setKandidat] = useState<KandidatSinonim[] | null>(null)
  const [terpilih, setTerpilih] = useState<Record<string, boolean>>({})
  const [labelDariCari, setLabelDariCari] = useState('')
  // Kosakata
  const [jenisKata, setJenisKata] = useState<'teks' | 'biasa'>('teks')
  const [daftarKata, setDaftarKata] = useState<KataKosakata[]>([])
  // Tak terjawab
  const [takTerjawab, setTakTerjawab] = useState<TakTerjawab[]>([])
  const [panelAksi, setPanelAksi] = useState<{ id: number; aksi: AksiTakTerjawab } | null>(null)
  const [aksiLabel, setAksiLabel] = useState('')
  const [aksiKata, setAksiKata] = useState('')
  const [aksiGrupId, setAksiGrupId] = useState('')
  const [aksiJawaban, setAksiJawaban] = useState('')
  // Usulan AI
  const [usulan, setUsulan] = useState<UsulanSinonim[]>([])

  const muatGrup = useCallback(async () => {
    if (!usahaId) return
    const d = await minta<Daftar<GrupSinonim>>(`/api/sinonim?usaha_id=${usahaId}&per_halaman=100`)
    setGrup(d.items)
  }, [usahaId])

  const muatKata = useCallback(async () => {
    if (!usahaId) return
    const d = await minta<Daftar<KataKosakata>>(
      `/api/sinonim/kata?usaha_id=${usahaId}&jenis=${jenisKata}&per_halaman=100`,
    )
    setDaftarKata(d.items)
  }, [usahaId, jenisKata])

  const muatTakTerjawab = useCallback(async () => {
    if (!usahaId) return
    const d = await minta<Daftar<TakTerjawab>>(`/api/sinonim/tak-terjawab?usaha_id=${usahaId}&per_halaman=100`)
    setTakTerjawab(d.items)
  }, [usahaId])

  const muatUsulan = useCallback(async () => {
    if (!usahaId) return
    const d = await minta<Daftar<UsulanSinonim>>(`/api/sinonim/usulan?usaha_id=${usahaId}&per_halaman=100`)
    setUsulan(d.items)
  }, [usahaId])

  const muat = useCallback(async () => {
    if (!usahaId) {
      setGrup([])
      setDaftarKata([])
      setTakTerjawab([])
      setUsulan([])
      return
    }
    try {
      await Promise.all([muatGrup(), muatKata(), muatTakTerjawab(), muatUsulan()])
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Data sinonim tidak bisa dimuat')
    }
  }, [usahaId, muatGrup, muatKata, muatTakTerjawab, muatUsulan])

  useEffect(() => {
    void muat()
  }, [muat])

  useEffect(() => {
    if (!usahaId) return
    void muatKata().catch((e: unknown) =>
      toast.error(e instanceof Error ? e.message : 'Kosakata tidak bisa dimuat'),
    )
  }, [muatKata, usahaId])

  async function tambahGrup() {
    if (!usahaId || !labelBaru.trim() || teksKeDaftar(kataBaru).length === 0) return
    setSibuk(true)
    try {
      await minta('/api/sinonim', {
        method: 'POST',
        body: JSON.stringify({
          usaha_id: usahaId,
          label: labelBaru.trim(),
          kata: teksKeDaftar(kataBaru),
          varian_typo: teksKeDaftar(typoBaru),
        }),
      })
      setLabelBaru('')
      setKataBaru('')
      setTypoBaru('')
      toast.success('Grup sinonim ditambahkan.')
      await muatGrup()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menambah grup sinonim')
    } finally {
      setSibuk(false)
    }
  }

  function mulaiEdit(g: GrupSinonim) {
    setEditId(g.id)
    setEditLabel(g.label)
    setEditKata(g.kata.join('\n'))
    setEditTypo((g.varian_typo ?? []).join('\n'))
  }

  async function simpanEdit(g: GrupSinonim) {
    if (!editLabel.trim() || teksKeDaftar(editKata).length === 0) return
    setSibuk(true)
    try {
      await minta(`/api/sinonim/${g.id}`, {
        method: 'PATCH',
        body: JSON.stringify({
          label: editLabel.trim(),
          kata: teksKeDaftar(editKata),
          varian_typo: teksKeDaftar(editTypo),
        }),
      })
      setEditId(null)
      toast.success('Grup sinonim diperbarui.')
      await muatGrup()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal memperbarui grup sinonim')
    } finally {
      setSibuk(false)
    }
  }

  /**
   * Bangkitkan varian typo (tetangga QWERTY, huruf hilang/ganda/tertukar)
   * dari kata-kata satu kata lewat backend, lalu gabung unik ke daftar
   * varian typo — pemilik memeriksa dan menyimpan sendiri.
   */
  async function bangkitkanVarian(
    kataTeks: string,
    typoSaatIni: string,
    setTypo: (v: string) => void,
  ) {
    const kata = teksKeDaftar(kataTeks).filter((k) => !k.includes(' '))
    if (kata.length === 0) {
      toast.error('Isi dulu minimal satu kata tunggal (bukan frasa) untuk dibangkitkan variannya.')
      return
    }
    setSibuk(true)
    try {
      const hasil: string[] = []
      for (const k of kata) {
        const r = await minta<{ varian: string[] }>('/api/sinonim/varian', {
          method: 'POST',
          body: JSON.stringify({ kata: k }),
        })
        hasil.push(...r.varian)
      }
      const gabungan = Array.from(new Set([...teksKeDaftar(typoSaatIni), ...hasil]))
      setTypo(gabungan.join('\n'))
      toast.success(`${hasil.length} varian typo dibangkitkan — periksa, hapus yang tidak pas, lalu simpan.`)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Varian typo tidak bisa dibangkitkan')
    } finally {
      setSibuk(false)
    }
  }

  /** Nonaktifkan/Aktifkan: PATCH aktif — grup tetap tersimpan. */
  async function alihAktif(g: GrupSinonim, aktif: boolean) {
    setSibuk(true)
    try {
      await minta(`/api/sinonim/${g.id}`, { method: 'PATCH', body: JSON.stringify({ aktif }) })
      toast.success(aktif ? 'Grup diaktifkan.' : 'Grup dinonaktifkan.')
      await muatGrup()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal mengubah status grup')
    } finally {
      setSibuk(false)
    }
  }

  /** Hapus: DELETE — grup hilang permanen dari server. */
  async function hapusGrup(g: GrupSinonim) {
    setSibuk(true)
    try {
      await minta(`/api/sinonim/${g.id}`, { method: 'DELETE' })
      toast.success('Grup sinonim dihapus permanen.')
      await muatGrup()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menghapus grup sinonim')
    } finally {
      setSibuk(false)
    }
  }

  function jalankanKonfirmasi() {
    if (!konfirmasi) return
    const { grup: g, jenis } = konfirmasi
    setKonfirmasi(null)
    if (jenis === 'hapus') void hapusGrup(g)
    else void alihAktif(g, false)
  }

  async function cariSinonim() {
    if (!usahaId || !kataCari.trim()) return
    setSibuk(true)
    try {
      const hasil = await minta<{ kandidat: KandidatSinonim[] }>('/api/sinonim/cari', {
        method: 'POST',
        body: JSON.stringify({ usaha_id: usahaId, kata: kataCari.trim(), pakai_ai: pakaiAi }),
      })
      setKandidat(hasil.kandidat)
      const awal: Record<string, boolean> = {}
      for (const k of hasil.kandidat) awal[k.kata] = true
      setTerpilih(awal)
      setLabelDariCari(kataCari.trim())
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Pencarian sinonim gagal')
    } finally {
      setSibuk(false)
    }
  }

  async function simpanDariCari() {
    if (!usahaId || !labelDariCari.trim()) return
    const kata = (kandidat ?? []).filter((k) => terpilih[k.kata]).map((k) => k.kata)
    if (kata.length === 0) return
    setSibuk(true)
    try {
      await minta('/api/sinonim', {
        method: 'POST',
        body: JSON.stringify({ usaha_id: usahaId, label: labelDariCari.trim(), kata }),
      })
      setKandidat(null)
      setTerpilih({})
      toast.success('Kandidat disimpan sebagai grup sinonim.')
      await muatGrup()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menyimpan grup sinonim')
    } finally {
      setSibuk(false)
    }
  }

  async function tambangUlang() {
    if (!usahaId) return
    setSibuk(true)
    try {
      const hasil = await minta<{ kata: number }>('/api/sinonim/tambang', {
        method: 'POST',
        body: JSON.stringify({ usaha_id: usahaId }),
      })
      toast.success(`Kosakata ditambang ulang: ${hasil.kata} kata.`)
      await muatKata()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Penambangan kosakata gagal')
    } finally {
      setSibuk(false)
    }
  }

  function bukaPanelAksi(t: TakTerjawab, aksi: AksiTakTerjawab) {
    setPanelAksi({ id: t.id, aksi })
    const dasar = t.saran_typo ?? t.teks
    setAksiLabel(dasar)
    setAksiKata(dasar)
    setAksiGrupId('')
    setAksiJawaban('')
  }

  async function kirimAksi(t: TakTerjawab) {
    if (!panelAksi) return
    const { aksi } = panelAksi
    const isi: Record<string, unknown> = { aksi }
    if (aksi === 'grup_baru') {
      if (!aksiLabel.trim() || teksKeDaftar(aksiKata).length === 0) return
      isi.label = aksiLabel.trim()
      isi.kata = teksKeDaftar(aksiKata)
    } else if (aksi === 'petakan') {
      if (!aksiGrupId || !aksiKata.trim()) return
      isi.grup_id = Number(aksiGrupId)
      isi.kata = [aksiKata.trim()]
    } else {
      if (!aksiJawaban.trim()) return
      isi.jawaban = aksiJawaban.trim()
    }
    setSibuk(true)
    try {
      await minta(`/api/sinonim/tak-terjawab/${t.id}/aksi`, { method: 'POST', body: JSON.stringify(isi) })
      setPanelAksi(null)
      toast.success('Pertanyaan tak terjawab ditindaklanjuti.')
      await Promise.all([muatTakTerjawab(), muatGrup()])
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Aksi gagal')
    } finally {
      setSibuk(false)
    }
  }

  async function abaikan(t: TakTerjawab) {
    setSibuk(true)
    try {
      await minta(`/api/sinonim/tak-terjawab/${t.id}/aksi`, {
        method: 'POST',
        body: JSON.stringify({ aksi: 'abaikan' }),
      })
      toast.success('Ditandai diabaikan.')
      await muatTakTerjawab()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal mengabaikan')
    } finally {
      setSibuk(false)
    }
  }

  async function sapuDokumen() {
    if (!usahaId) return
    setSibuk(true)
    try {
      const hasil = await minta<{ dibuat: number }>('/api/sinonim/sapu', {
        method: 'POST',
        body: JSON.stringify({ usaha_id: usahaId }),
      })
      toast.success(`Sapu dokumen selesai: ${hasil.dibuat} usulan grup dibuat.`)
      await muatUsulan()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Sapu dokumen gagal')
    } finally {
      setSibuk(false)
    }
  }

  async function aksiUsulan(u: UsulanSinonim, setuju: boolean) {
    setSibuk(true)
    try {
      await minta(`/api/sinonim/usulan/${u.id}/${setuju ? 'setujui' : 'tolak'}`, {
        method: 'POST',
        body: JSON.stringify({}),
      })
      toast.success(setuju ? 'Usulan disetujui dan menjadi grup sinonim.' : 'Usulan ditolak.')
      await Promise.all([muatUsulan(), muatGrup()])
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Aksi usulan gagal')
    } finally {
      setSibuk(false)
    }
  }

  const grupUsaha = grup.filter((g) => g.usaha_id !== null)

  return (
    <div className="space-y-6">
      {/* ------------------------------------------------ Grup sinonim */}
      <Kartu>
        <KepalaKartu>
          <JudulKartu>
            <Languages className="mr-2 inline h-5 w-5" /> Grup Sinonim
          </JudulKartu>
          <DeskripsiKartu>
            Kata-kata dalam satu grup dianggap setara saat auto-reply mencocokkan pertanyaan pelanggan. Grup
            kamus dasar bersifat global dan hanya-baca.
          </DeskripsiKartu>
        </KepalaKartu>
        <IsiKartu className="space-y-4">
          {grup.length === 0 ? (
            <KeadaanKosong judul="Belum ada grup sinonim" deskripsi="Tambahkan grup pertama di bawah." ikon={Languages} />
          ) : (
            <ul className="divide-y">
              {grup.map((g) => {
                const global = g.usaha_id === null
                const sedangEdit = editId === g.id
                return (
                  <li key={g.id} className="py-3">
                    {sedangEdit ? (
                      <div className="space-y-3">
                        <KolomForm id={`sinonim-edit-label-${g.id}`} label="Label grup">
                          <Masukan
                            id={`sinonim-edit-label-${g.id}`}
                            value={editLabel}
                            onChange={(e) => setEditLabel(e.target.value)}
                          />
                        </KolomForm>
                        <KolomForm id={`sinonim-edit-kata-${g.id}`} label="Kata (satu kata per baris)">
                          <AreaTeks
                            id={`sinonim-edit-kata-${g.id}`}
                            value={editKata}
                            onChange={(e) => setEditKata(e.target.value)}
                            className="min-h-20"
                          />
                        </KolomForm>
                        <KolomForm id={`sinonim-edit-typo-${g.id}`} label="Varian typo (satu per baris, opsional)">
                          <AreaTeks
                            id={`sinonim-edit-typo-${g.id}`}
                            value={editTypo}
                            onChange={(e) => setEditTypo(e.target.value)}
                            className="min-h-16"
                          />
                          <Tombol
                            ukuran="sm"
                            varian="garis"
                            className="mt-2"
                            disabled={sibuk}
                            onClick={() => void bangkitkanVarian(editKata, editTypo, setEditTypo)}
                          >
                            Bangkitkan varian typo dari kata
                          </Tombol>
                        </KolomForm>
                        <div className="flex gap-2">
                          <Tombol
                            ukuran="sm"
                            onClick={() => void simpanEdit(g)}
                            disabled={sibuk || !editLabel.trim() || teksKeDaftar(editKata).length === 0}
                          >
                            Simpan
                          </Tombol>
                          <Tombol ukuran="sm" varian="garis" onClick={() => setEditId(null)} disabled={sibuk}>
                            Batal
                          </Tombol>
                        </div>
                      </div>
                    ) : (
                      <div className="flex flex-wrap items-start justify-between gap-3">
                        <div className="min-w-0">
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="font-medium">{g.label}</span>
                            {global ? (
                              <Lencana warna="info" ukuran="sm">
                                Kamus dasar
                              </Lencana>
                            ) : null}
                            {!g.aktif ? (
                              <Lencana warna="netral" ukuran="sm">
                                nonaktif
                              </Lencana>
                            ) : null}
                          </div>
                          <p className="mt-0.5 text-sm text-muted-foreground">{g.kata.join(', ')}</p>
                          {g.varian_typo.length > 0 ? (
                            <p className="mt-0.5 text-xs text-muted-foreground">
                              varian typo: {g.varian_typo.join(', ')}
                            </p>
                          ) : null}
                        </div>
                        {global ? null : (
                          <div className="flex shrink-0 items-center gap-2">
                            <Tombol ukuran="sm" varian="garis" disabled={sibuk} onClick={() => mulaiEdit(g)}>
                              <Pencil /> Edit
                            </Tombol>
                            <Sakelar
                              checked={g.aktif}
                              disabled={sibuk}
                              aria-label={`Aktifkan/nonaktifkan grup ${g.label}`}
                              onCheckedChange={(v) => {
                                if (!v) setKonfirmasi({ grup: g, jenis: 'nonaktif' })
                                else void alihAktif(g, true)
                              }}
                            />
                            <Dropdown>
                              <PemicuDropdown asChild>
                                <Tombol
                                  varian="hantu"
                                  ukuran="ikon-sm"
                                  aria-label={`Aksi lain untuk grup ${g.label}`}
                                  disabled={sibuk}
                                >
                                  <Ellipsis />
                                </Tombol>
                              </PemicuDropdown>
                              <IsiDropdown align="end">
                                <ItemDropdown bahaya onSelect={() => setKonfirmasi({ grup: g, jenis: 'hapus' })}>
                                  <Trash2 /> Hapus
                                </ItemDropdown>
                              </IsiDropdown>
                            </Dropdown>
                          </div>
                        )}
                      </div>
                    )}
                  </li>
                )
              })}
            </ul>
          )}

          <div className="space-y-3 border-t pt-4">
            <div className="grid gap-3 md:grid-cols-2">
              <KolomForm id="sinonim-baru-label" label="Label grup baru">
                <Masukan
                  id="sinonim-baru-label"
                  value={labelBaru}
                  onChange={(e) => setLabelBaru(e.target.value)}
                  placeholder="mis. harga"
                />
              </KolomForm>
              <KolomForm id="sinonim-baru-kata" label="Kata (satu kata per baris)">
                <AreaTeks
                  id="sinonim-baru-kata"
                  value={kataBaru}
                  onChange={(e) => setKataBaru(e.target.value)}
                  placeholder={'harga\nbiaya\ntarif'}
                  className="min-h-20"
                />
              </KolomForm>
            </div>
            <button
              type="button"
              className="text-sm font-semibold text-primary-kuat hover:underline"
              aria-expanded={tampilTypoBaru}
              onClick={() => setTampilTypoBaru(!tampilTypoBaru)}
            >
              {tampilTypoBaru ? 'Sembunyikan lanjutan' : 'Lanjutan: varian typo'}
            </button>
            {tampilTypoBaru ? (
              <KolomForm id="sinonim-baru-typo" label="Varian typo (satu per baris, opsional)">
                <AreaTeks
                  id="sinonim-baru-typo"
                  value={typoBaru}
                  onChange={(e) => setTypoBaru(e.target.value)}
                  placeholder={'hrga\nbiay'}
                  className="min-h-16"
                />
                <Tombol
                  ukuran="sm"
                  varian="garis"
                  className="mt-2"
                  disabled={sibuk}
                  onClick={() => void bangkitkanVarian(kataBaru, typoBaru, setTypoBaru)}
                >
                  Bangkitkan varian typo dari kata
                </Tombol>
              </KolomForm>
            ) : null}
            <Tombol
              onClick={() => void tambahGrup()}
              disabled={sibuk || !labelBaru.trim() || teksKeDaftar(kataBaru).length === 0}
            >
              <Plus /> Tambah grup
            </Tombol>
          </div>
        </IsiKartu>
      </Kartu>

      {/* ------------------------------------------------ Cari sinonim */}
      <Kartu>
        <KepalaKartu>
          <JudulKartu>
            <Search className="mr-2 inline h-5 w-5" /> Cari Sinonim
          </JudulKartu>
          <DeskripsiKartu>
            Cari kandidat kata setara dari kamus dasar, grup usaha, dokumen, dan (opsional) AI, lalu simpan
            pilihanmu sebagai grup baru.
          </DeskripsiKartu>
        </KepalaKartu>
        <IsiKartu className="space-y-4">
          <div className="flex flex-wrap items-end gap-3">
            <KolomForm id="sinonim-cari-kata" label="Kata yang dicari">
              <Masukan
                id="sinonim-cari-kata"
                value={kataCari}
                onChange={(e) => setKataCari(e.target.value)}
                placeholder="mis. harga"
              />
            </KolomForm>
            <label className="flex items-center gap-2 pb-2.5 text-sm">
              <KotakCentang checked={pakaiAi} onCheckedChange={(v) => setPakaiAi(v === true)} />
              Pakai AI
            </label>
            <Tombol onClick={() => void cariSinonim()} disabled={sibuk || !kataCari.trim()}>
              <Search /> Cari
            </Tombol>
          </div>
          {kandidat !== null ? (
            kandidat.length === 0 ? (
              <p className="text-sm text-muted-foreground">Tidak ada kandidat untuk kata ini.</p>
            ) : (
              <div className="space-y-3">
                <ul className="divide-y rounded-lg border">
                  {kandidat.map((k) => (
                    <li key={k.kata} className="flex items-center gap-3 px-3 py-2">
                      <KotakCentang
                        checked={!!terpilih[k.kata]}
                        onCheckedChange={(v) => setTerpilih({ ...terpilih, [k.kata]: v === true })}
                        aria-label={`Pilih kandidat ${k.kata}`}
                      />
                      <span className="min-w-0 flex-1 text-sm font-medium">{k.kata}</span>
                      <Lencana warna={warnaSumber(k.sumber)} ukuran="sm">
                        {k.sumber}
                      </Lencana>
                    </li>
                  ))}
                </ul>
                <div className="flex flex-wrap items-end gap-3">
                  <KolomForm id="sinonim-cari-label" label="Label grup">
                    <Masukan
                      id="sinonim-cari-label"
                      value={labelDariCari}
                      onChange={(e) => setLabelDariCari(e.target.value)}
                    />
                  </KolomForm>
                  <Tombol
                    onClick={() => void simpanDariCari()}
                    disabled={
                      sibuk || !labelDariCari.trim() || !Object.values(terpilih).some(Boolean)
                    }
                  >
                    Simpan sebagai grup
                  </Tombol>
                </div>
              </div>
            )
          ) : null}
        </IsiKartu>
      </Kartu>

      {/* ------------------------------------------------ Kosakata */}
      <Kartu>
        <KepalaKartu>
          <JudulKartu>
            <BookMarked className="mr-2 inline h-5 w-5" /> Kosakata
          </JudulKartu>
          <DeskripsiKartu>
            Kata dari dokumen (teks) dan kata yang benar-benar dipakai pelanggan (biasa). Klik kata untuk
            mengisinya ke Cari Sinonim.
          </DeskripsiKartu>
        </KepalaKartu>
        <IsiKartu className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex gap-2" role="group" aria-label="Jenis kosakata">
              <Tombol
                ukuran="sm"
                varian={jenisKata === 'teks' ? 'utama' : 'garis'}
                onClick={() => setJenisKata('teks')}
              >
                Kata Teks
              </Tombol>
              <Tombol
                ukuran="sm"
                varian={jenisKata === 'biasa' ? 'utama' : 'garis'}
                onClick={() => setJenisKata('biasa')}
              >
                Kata Biasa
              </Tombol>
            </div>
            <Tombol ukuran="sm" varian="garis" onClick={() => void tambangUlang()} disabled={sibuk}>
              Tambang ulang kosakata
            </Tombol>
          </div>
          {daftarKata.length === 0 ? (
            <p className="text-sm text-muted-foreground">Belum ada kosakata untuk jenis ini.</p>
          ) : (
            <div className="overflow-x-auto rounded-lg border">
              <table className="w-full text-sm">
                <thead>
                  <tr className="border-b bg-muted/40 text-left text-xs text-muted-foreground">
                    <th className="px-3 py-2 font-semibold">Kata</th>
                    <th className="px-3 py-2 font-semibold">Frekuensi dokumen</th>
                    <th className="px-3 py-2 font-semibold">Frekuensi chat</th>
                    <th className="px-3 py-2 font-semibold">Grup</th>
                  </tr>
                </thead>
                <tbody className="divide-y">
                  {daftarKata.map((k) => (
                    <tr
                      key={k.kata}
                      className="cursor-pointer hover:bg-muted/40"
                      onClick={() => setKataCari(k.kata)}
                      title="Klik untuk mengisi ke Cari Sinonim"
                    >
                      <td className="px-3 py-2 font-medium">{k.kata}</td>
                      <td className="px-3 py-2">{k.frekuensi_dokumen}</td>
                      <td className="px-3 py-2">{k.frekuensi_chat}</td>
                      <td className="px-3 py-2">
                        {k.punya_grup ? (
                          <Lencana warna="success" ukuran="sm">
                            ada grup
                          </Lencana>
                        ) : (
                          <Lencana warna="netral" ukuran="sm">
                            belum
                          </Lencana>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </IsiKartu>
      </Kartu>

      {/* ------------------------------------------------ Tak terjawab */}
      <Kartu>
        <KepalaKartu>
          <JudulKartu>Pertanyaan Tak Terjawab</JudulKartu>
          <DeskripsiKartu>
            Pertanyaan pelanggan yang tidak terjawab bank maupun AI. Tindaklanjuti menjadi grup sinonim,
            petakan ke grup yang ada, jadikan entri bank, atau abaikan.
          </DeskripsiKartu>
        </KepalaKartu>
        <IsiKartu className="space-y-4">
          {takTerjawab.length === 0 ? (
            <KeadaanKosong
              judul="Tidak ada antrean"
              deskripsi="Semua pertanyaan pelanggan sudah tertangani."
            />
          ) : (
            <ul className="divide-y">
              {takTerjawab.map((t) => {
                const panel = panelAksi?.id === t.id ? panelAksi : null
                return (
                  <li key={t.id} className="py-3">
                    <div className="flex flex-wrap items-start justify-between gap-3">
                      <div className="min-w-0">
                        <p className="font-medium">{t.teks}</p>
                        <p className="mt-0.5 text-xs text-muted-foreground">
                          sumber: {t.sumber} · {t.jumlah_kejadian}× kejadian · status: {t.status}
                        </p>
                        {t.saran_typo ? (
                          <p className="mt-0.5 text-xs text-info-kuat">Saran typo: {t.saran_typo}</p>
                        ) : null}
                      </div>
                      <div className="flex shrink-0 flex-wrap gap-1.5">
                        <Tombol ukuran="sm" varian="garis" disabled={sibuk} onClick={() => bukaPanelAksi(t, 'grup_baru')}>
                          Buat grup
                        </Tombol>
                        <Tombol ukuran="sm" varian="garis" disabled={sibuk} onClick={() => bukaPanelAksi(t, 'petakan')}>
                          Petakan
                        </Tombol>
                        <Tombol ukuran="sm" varian="garis" disabled={sibuk} onClick={() => bukaPanelAksi(t, 'bank')}>
                          Jadikan bank
                        </Tombol>
                        <Tombol ukuran="sm" varian="hantu" disabled={sibuk} onClick={() => void abaikan(t)}>
                          Abaikan
                        </Tombol>
                      </div>
                    </div>
                    {panel ? (
                      <div className="mt-3 space-y-3 rounded-lg border bg-muted/30 p-3">
                        {panel.aksi === 'grup_baru' ? (
                          <div className="grid gap-3 md:grid-cols-2">
                            <KolomForm id={`tt-label-${t.id}`} label="Label grup baru">
                              <Masukan
                                id={`tt-label-${t.id}`}
                                value={aksiLabel}
                                onChange={(e) => setAksiLabel(e.target.value)}
                              />
                            </KolomForm>
                            <KolomForm id={`tt-kata-${t.id}`} label="Kata (satu kata per baris)">
                              <AreaTeks
                                id={`tt-kata-${t.id}`}
                                value={aksiKata}
                                onChange={(e) => setAksiKata(e.target.value)}
                                className="min-h-16"
                              />
                            </KolomForm>
                          </div>
                        ) : panel.aksi === 'petakan' ? (
                          <div className="grid gap-3 md:grid-cols-2">
                            <KolomForm id={`tt-grup-${t.id}`} label="Grup tujuan">
                              <select
                                id={`tt-grup-${t.id}`}
                                className="w-full rounded-md border bg-background px-3 py-2"
                                value={aksiGrupId}
                                onChange={(e) => setAksiGrupId(e.target.value)}
                              >
                                <option value="">— pilih grup —</option>
                                {grupUsaha.map((g) => (
                                  <option key={g.id} value={g.id}>
                                    {g.label}
                                  </option>
                                ))}
                              </select>
                            </KolomForm>
                            <KolomForm id={`tt-petakan-kata-${t.id}`} label="Kata yang dipetakan">
                              <Masukan
                                id={`tt-petakan-kata-${t.id}`}
                                value={aksiKata}
                                onChange={(e) => setAksiKata(e.target.value)}
                              />
                            </KolomForm>
                          </div>
                        ) : (
                          <KolomForm id={`tt-jawaban-${t.id}`} label="Jawaban bank">
                            <AreaTeks
                              id={`tt-jawaban-${t.id}`}
                              value={aksiJawaban}
                              onChange={(e) => setAksiJawaban(e.target.value)}
                              placeholder="Jawaban yang akan disimpan ke bank jawaban"
                              className="min-h-16"
                            />
                          </KolomForm>
                        )}
                        <div className="flex gap-2">
                          <Tombol ukuran="sm" onClick={() => void kirimAksi(t)} disabled={sibuk}>
                            Kirim
                          </Tombol>
                          <Tombol ukuran="sm" varian="garis" onClick={() => setPanelAksi(null)} disabled={sibuk}>
                            Batal
                          </Tombol>
                        </div>
                      </div>
                    ) : null}
                  </li>
                )
              })}
            </ul>
          )}
        </IsiKartu>
      </Kartu>

      {/* ------------------------------------------------ Usulan AI */}
      <Kartu>
        <KepalaKartu>
          <JudulKartu>
            <Sparkles className="mr-2 inline h-5 w-5" /> Usulan AI
          </JudulKartu>
          <DeskripsiKartu>
            Usulan grup sinonim dari penyapuan kosakata dokumen oleh AI. Setujui untuk menjadikannya grup
            sinonim usaha.
          </DeskripsiKartu>
        </KepalaKartu>
        <IsiKartu className="space-y-4">
          <Tombol ukuran="sm" varian="garis" onClick={() => void sapuDokumen()} disabled={sibuk}>
            <Sparkles /> Sapu dokumen (AI)
          </Tombol>
          {usulan.length === 0 ? (
            <p className="text-sm text-muted-foreground">Belum ada usulan menunggu persetujuan.</p>
          ) : (
            <ul className="divide-y">
              {usulan.map((u) => (
                <li key={u.id} className="flex flex-wrap items-start justify-between gap-3 py-3">
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-medium">{u.label}</span>
                      <Lencana warna={warnaSumber(u.sumber)} ukuran="sm">
                        {u.sumber}
                      </Lencana>
                    </div>
                    <p className="mt-0.5 text-sm text-muted-foreground">{u.kata.join(', ')}</p>
                    <p className="mt-0.5 text-xs text-muted-foreground">{formatWaktu(u.dibuat_pada)}</p>
                  </div>
                  <div className="flex shrink-0 gap-1.5">
                    <Tombol ukuran="sm" varian="garis" disabled={sibuk} onClick={() => void aksiUsulan(u, true)}>
                      Setujui
                    </Tombol>
                    <Tombol ukuran="sm" varian="hantu" disabled={sibuk} onClick={() => void aksiUsulan(u, false)}>
                      Tolak
                    </Tombol>
                  </div>
                </li>
              ))}
            </ul>
          )}
        </IsiKartu>
      </Kartu>

      {/* Satu dialog konfirmasi bersama untuk aksi grup usaha */}
      <Konfirmasi open={konfirmasi !== null} onOpenChange={(buka) => { if (!buka) setKonfirmasi(null) }}>
        {konfirmasi?.jenis === 'hapus' ? (
          <IsiKonfirmasi
            judul={`Hapus grup "${konfirmasi.grup.label}" secara permanen?`}
            deskripsi="Grup sinonim DIHAPUS PERMANEN dari server dan tidak bisa dikembalikan. Kata-katanya tidak lagi dianggap setara oleh auto-reply. Untuk berhenti sementara, pakai Nonaktifkan."
            labelLanjut="Hapus"
            onLanjut={jalankanKonfirmasi}
          />
        ) : konfirmasi?.jenis === 'nonaktif' ? (
          <IsiKonfirmasi
            judul={`Nonaktifkan grup "${konfirmasi.grup.label}"?`}
            deskripsi="Grup tidak dipakai auto-reply selama nonaktif. Grup tetap tersimpan — aktifkan lagi kapan saja dari halaman ini."
            labelLanjut="Nonaktifkan"
            onLanjut={jalankanKonfirmasi}
          />
        ) : null}
      </Konfirmasi>
    </div>
  )
}
