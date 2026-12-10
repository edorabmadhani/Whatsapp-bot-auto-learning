import { createFileRoute } from '@tanstack/react-router'
import { Bot, Building2, Pencil, Plus, Power, PowerOff, Save, Trash2 } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KolomForm } from '@/components/form/kolom'
import { IsiKonfirmasi, KeadaanKosong, Konfirmasi, PemicuKonfirmasi } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Lencana } from '@/components/ui/lencana'
import { AreaTeks, Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import { type Daftar, type Persona, type SetelanUltiwa, type Usaha, minta } from '@/lib/ultiwa-api'

export const Route = createFileRoute('/_app/usaha')({
  component: HalamanUsaha,
})

interface DraftPersona {
  nama: string
  karakter: string
  gaya_bahasa: string
  instruksi_wajib: string
  larangan: string
}

const DRAFT_KOSONG: DraftPersona = { nama: '', karakter: '', gaya_bahasa: '', instruksi_wajib: '', larangan: '' }

function draftDari(p: Persona | null): DraftPersona {
  if (!p) return DRAFT_KOSONG
  return {
    nama: p.nama,
    karakter: p.karakter,
    gaya_bahasa: p.gaya_bahasa,
    instruksi_wajib: p.instruksi_wajib ?? '',
    larangan: p.larangan ?? '',
  }
}

function BarisPersona({ label, nilai }: { label: string; nilai: string | null }) {
  return (
    <div className="grid gap-0.5 sm:grid-cols-[180px_1fr] sm:gap-3">
      <dt className="text-xs font-semibold tracking-wide text-muted-foreground uppercase">{label}</dt>
      <dd className="text-sm whitespace-pre-wrap">{nilai?.trim() ? nilai : '—'}</dd>
    </div>
  )
}

/**
 * Persona CS per usaha — pola Edit yang sama dengan daftar usaha:
 * tampilan tersimpan hanya-baca; formulir (Simpan + Batal) hanya
 * muncul untuk usaha yang diklik Edit/Atur persona.
 */
function BagianPersona({ daftar }: { daftar: Usaha[] }) {
  const [persona, setPersona] = useState<Record<number, Persona | null>>({})
  const [editId, setEditId] = useState<number | null>(null)
  const [draft, setDraft] = useState<DraftPersona>(DRAFT_KOSONG)
  const [sibuk, setSibuk] = useState(false)

  const muatSatu = useCallback(async (usahaId: number) => {
    try {
      const r = await minta<{ persona: Persona | null }>(`/api/persona/${usahaId}`)
      setPersona((lama) => ({ ...lama, [usahaId]: r.persona }))
    } catch {
      // Persona gagal dimuat tidak boleh menghalangi halaman usaha.
      setPersona((lama) => ({ ...lama, [usahaId]: lama[usahaId] ?? null }))
    }
  }, [])

  useEffect(() => {
    for (const u of daftar) void muatSatu(u.id)
  }, [daftar, muatSatu])

  async function simpan(u: Usaha) {
    if (!draft.nama.trim()) return
    setSibuk(true)
    try {
      await minta(`/api/persona/${u.id}`, {
        method: 'PUT',
        body: JSON.stringify({
          nama: draft.nama.trim(),
          karakter: draft.karakter,
          gaya_bahasa: draft.gaya_bahasa,
          instruksi_wajib: draft.instruksi_wajib,
          larangan: draft.larangan,
        }),
      })
      setEditId(null)
      toast.success(`Persona usaha “${u.nama}” disimpan.`)
      await muatSatu(u.id)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Persona gagal disimpan')
    } finally {
      setSibuk(false)
    }
  }

  /** Hapus persona: DELETE permanen — CS usaha kembali ke prompt bawaan. */
  async function hapus(u: Usaha) {
    setSibuk(true)
    try {
      await minta(`/api/persona/${u.id}`, { method: 'DELETE' })
      setPersona((lama) => ({ ...lama, [u.id]: null }))
      toast.success(`Persona usaha “${u.nama}” dihapus.`)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Persona gagal dihapus')
    } finally {
      setSibuk(false)
    }
  }

  if (daftar.length === 0) return null

  return (
    <Kartu>
      <KepalaKartu>
        <div>
          <JudulKartu>Persona CS</JudulKartu>
          <DeskripsiKartu>
            Nama, karakter, dan gaya bahasa bot CS tiap usaha. Persona dipakai <strong>auto-reply</strong> dan{' '}
            <strong>Latihan/ujian</strong> usaha itu. Ia mengatur suara bot, bukan fakta — jawaban tetap berdasar
            bank jawaban, dokumen, dan konteks percakapan.
          </DeskripsiKartu>
        </div>
      </KepalaKartu>
      <IsiKartu className="space-y-4">
        <ul className="divide-y">
          {daftar.map((u) => {
            const p = persona[u.id] ?? null
            const sedangEdit = editId === u.id
            return (
              <li key={u.id} className="space-y-3 py-4 first:pt-0 last:pb-0">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <p className="flex items-center gap-2 text-sm font-semibold">
                    <Bot className="size-4" /> {u.nama}
                    {p ? (
                      <span className="text-xs font-normal text-muted-foreground">— bot “{p.nama}”</span>
                    ) : (
                      <Lencana warna="netral" ukuran="sm">
                        belum diatur
                      </Lencana>
                    )}
                  </p>
                  {!sedangEdit ? (
                    <div className="flex flex-wrap gap-2">
                      <Tombol
                        type="button"
                        varian="garis"
                        disabled={sibuk}
                        onClick={() => {
                          setEditId(u.id)
                          setDraft(draftDari(p))
                        }}
                      >
                        <Pencil /> {p ? 'Edit' : 'Atur persona'}
                      </Tombol>
                      {p ? (
                        <Konfirmasi>
                          <PemicuKonfirmasi asChild>
                            <Tombol type="button" varian="bahaya" disabled={sibuk}>
                              <Trash2 /> Hapus persona
                            </Tombol>
                          </PemicuKonfirmasi>
                          <IsiKonfirmasi
                            judul={`Hapus persona usaha "${u.nama}"?`}
                            deskripsi="Persona DIHAPUS PERMANEN dari server. CS usaha ini kembali memakai sapaan bawaan yang generik di auto-reply dan Latihan. Untuk mengubah isi persona, pakai Edit."
                            labelLanjut="Hapus"
                            onLanjut={() => void hapus(u)}
                          />
                        </Konfirmasi>
                      ) : null}
                    </div>
                  ) : null}
                </div>
                {sedangEdit ? (
                  <form
                    className="space-y-3"
                    onSubmit={(e) => {
                      e.preventDefault()
                      void simpan(u)
                    }}
                  >
                    <KolomForm id={`persona-nama-${u.id}`} label="Nama bot" wajib>
                      <Masukan
                        id={`persona-nama-${u.id}`}
                        placeholder="mis. Sinta"
                        value={draft.nama}
                        onChange={(e) => setDraft({ ...draft, nama: e.target.value })}
                        autoFocus
                      />
                    </KolomForm>
                    <KolomForm
                      id={`persona-karakter-${u.id}`}
                      label="Karakter"
                      petunjuk="Kepribadian bot: sifat, sikap, dan cara memperlakukan pelanggan."
                    >
                      <AreaTeks
                        id={`persona-karakter-${u.id}`}
                        placeholder="mis. Ceria dan hangat; selalu memperkenalkan diri di balasan pertama; sabar menghadapi pelanggan yang bingung."
                        value={draft.karakter}
                        onChange={(e) => setDraft({ ...draft, karakter: e.target.value })}
                      />
                    </KolomForm>
                    <KolomForm
                      id={`persona-gaya-${u.id}`}
                      label="Gaya bahasa & sapaan"
                      petunjuk="Nada bicara, kata ganti diri bot, dan cara menyapa pelanggan."
                    >
                      <AreaTeks
                        id={`persona-gaya-${u.id}`}
                        placeholder="mis. Santai tapi sopan. Sebut diri sendiri 'aku', panggil pelanggan 'Kak'. Hindari bahasa terlalu formal."
                        value={draft.gaya_bahasa}
                        onChange={(e) => setDraft({ ...draft, gaya_bahasa: e.target.value })}
                      />
                    </KolomForm>
                    <KolomForm
                      id={`persona-wajib-${u.id}`}
                      label="Instruksi wajib (opsional)"
                      petunjuk="Hal yang harus selalu dilakukan bot."
                    >
                      <AreaTeks
                        id={`persona-wajib-${u.id}`}
                        placeholder="mis. Selalu tawarkan bantuan lanjutan di akhir jawaban."
                        value={draft.instruksi_wajib}
                        onChange={(e) => setDraft({ ...draft, instruksi_wajib: e.target.value })}
                      />
                    </KolomForm>
                    <KolomForm
                      id={`persona-larangan-${u.id}`}
                      label="Larangan (opsional)"
                      petunjuk="Hal yang tidak boleh dilakukan/diucapkan bot."
                    >
                      <AreaTeks
                        id={`persona-larangan-${u.id}`}
                        placeholder="mis. Jangan pernah menjanjikan diskon atau harga di luar daftar resmi."
                        value={draft.larangan}
                        onChange={(e) => setDraft({ ...draft, larangan: e.target.value })}
                      />
                    </KolomForm>
                    <div className="flex flex-wrap gap-2">
                      <Tombol type="submit" varian="garis" disabled={sibuk || !draft.nama.trim()}>
                        <Save /> Simpan
                      </Tombol>
                      <Tombol type="button" varian="hantu" disabled={sibuk} onClick={() => setEditId(null)}>
                        Batal
                      </Tombol>
                    </div>
                  </form>
                ) : p ? (
                  <dl className="space-y-2">
                    <BarisPersona label="Nama bot" nilai={p.nama} />
                    <BarisPersona label="Karakter" nilai={p.karakter} />
                    <BarisPersona label="Gaya bahasa & sapaan" nilai={p.gaya_bahasa} />
                    <BarisPersona label="Instruksi wajib" nilai={p.instruksi_wajib} />
                    <BarisPersona label="Larangan" nilai={p.larangan} />
                  </dl>
                ) : (
                  <p className="text-sm text-muted-foreground">
                    Belum diatur — CS usaha ini memakai sapaan bawaan yang generik.
                  </p>
                )}
              </li>
            )
          })}
        </ul>
      </IsiKartu>
    </Kartu>
  )
}

function HalamanUsaha() {
  const [setelan, setSetelan] = useState<SetelanUltiwa | null>(null)
  const [daftar, setDaftar] = useState<Usaha[]>([])
  const [namaBaru, setNamaBaru] = useState('')
  const [setujuTos, setSetujuTos] = useState(false)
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
    if (!namaBaru.trim() || !setujuTos) return
    setSibuk(true)
    try {
      await minta('/api/usaha', {
        method: 'POST',
        body: JSON.stringify({ nama: namaBaru.trim(), setuju_tos: true }),
      })
      setNamaBaru('')
      setSetujuTos(false)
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
      <div className="space-y-4">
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
        <BagianPersona daftar={daftar} />
      </div>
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
            <label className="flex items-center gap-2 pb-2 text-sm text-muted-foreground">
              <input
                type="checkbox"
                checked={setujuTos}
                onChange={(e) => setSetujuTos(e.target.checked)}
              />
              Saya menyetujui Syarat &amp; Ketentuan layanan
            </label>
            <Tombol type="submit" disabled={sibuk || !namaBaru.trim() || !setujuTos}>
              <Plus /> Tambah usaha
            </Tombol>
          </form>
        </IsiKartu>
      </Kartu>
      <BagianPersona daftar={daftar} />
    </div>
  )
}
