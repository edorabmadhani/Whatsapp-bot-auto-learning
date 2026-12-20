import { createFileRoute } from '@tanstack/react-router'
import { CalendarClock, Check, GraduationCap, Pencil, Play, Power, PowerOff, Save, Trash2, X } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { IsiKonfirmasi, KeadaanKosong, Konfirmasi, PemicuKonfirmasi } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Lencana } from '@/components/ui/lencana'
import { Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import {
  type Daftar,
  type DetailLatihan,
  type JadwalLatihan,
  type SesiLatihan,
  type Usaha,
  formatWaktu,
  minta,
} from '@/lib/wabot-api'

export const Route = createFileRoute('/_app/latihan')({
  component: HalamanLatihan,
})

function lencanaMode(mode: string) {
  return mode === 'ujian'
    ? 'bg-amber-100 text-amber-800 dark:bg-amber-900 dark:text-amber-200'
    : 'bg-sky-100 text-sky-800 dark:bg-sky-900 dark:text-sky-200'
}

function HalamanLatihan() {
  const [usaha, setUsaha] = useState<Usaha[]>([])
  const [usahaId, setUsahaId] = useState<number | null>(null)
  const [mode, setMode] = useState<'latihan' | 'ujian'>('latihan')
  const [topik, setTopik] = useState('')
  const [giliran, setGiliran] = useState(5)
  const [sesi, setSesi] = useState<SesiLatihan[]>([])
  const [detail, setDetail] = useState<DetailLatihan | null>(null)
  const [sibuk, setSibuk] = useState(false)

  const muatDaftar = useCallback(async () => {
    try {
      const [u, d] = await Promise.all([
        minta<Daftar<Usaha>>('/api/usaha?per_halaman=100'),
        minta<Daftar<SesiLatihan>>('/api/latihan?per_halaman=100'),
      ])
      setUsaha(u.items)
      setUsahaId((lama) => lama ?? u.items[0]?.id ?? null)
      setSesi(d.items)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Data latihan tidak bisa dimuat')
    }
  }, [])

  const muatDetail = useCallback(async (id: number) => {
    try {
      setDetail(await minta<DetailLatihan>(`/api/latihan/${id}`))
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Detail sesi tidak bisa dimuat')
    }
  }, [])

  useEffect(() => {
    void muatDaftar()
  }, [muatDaftar])

  // Polling selama sesi terpilih masih berjalan.
  useEffect(() => {
    if (!detail || detail.status !== 'berjalan') return
    const t = setInterval(() => {
      void muatDetail(detail.id)
      void muatDaftar()
    }, 3000)
    return () => clearInterval(t)
  }, [detail, muatDetail, muatDaftar])

  async function mulai() {
    if (!usahaId) return
    setSibuk(true)
    try {
      const baru = await minta<SesiLatihan>('/api/latihan', {
        method: 'POST',
        body: JSON.stringify({ usaha_id: usahaId, mode, topik: topik.trim() || null, jumlah_giliran: giliran }),
      })
      toast.success('Sesi dimulai. Bot siswa dan juri sedang bekerja.')
      setTopik('')
      await muatDaftar()
      await muatDetail(baru.id)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Sesi gagal dimulai')
    } finally {
      setSibuk(false)
    }
  }

  async function putuskan(usulanId: number, aksi: 'setujui' | 'tolak') {
    if (!detail) return
    setSibuk(true)
    try {
      await minta(`/api/latihan/${detail.id}/usulan/${usulanId}/${aksi}`, { method: 'POST' })
      toast.success(aksi === 'setujui' ? 'Usulan masuk ke bank jawaban.' : 'Usulan ditolak.')
      await muatDetail(detail.id)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Keputusan gagal disimpan')
    } finally {
      setSibuk(false)
    }
  }

  return (
    <div className="space-y-6">
      <Kartu>
        <KepalaKartu>
          <JudulKartu>
            <GraduationCap className="mr-2 inline h-5 w-5" /> Latihan &amp; Ujian
          </JudulKartu>
          <DeskripsiKartu>
            Bot siswa berlatih melawan CS WaBotLearning (bank jawaban + AI), bot juri menilai dan mengusulkan koreksi bank.
            Semua berjalan internal — tidak ada pesan WhatsApp yang dikirim.
          </DeskripsiKartu>
        </KepalaKartu>
        <IsiKartu className="space-y-4">
          <div className="flex flex-wrap items-end gap-3">
            <label className="space-y-1">
              <span className="text-sm font-medium">Usaha</span>
              <select
                className="block rounded-md border bg-background px-3 py-2"
                value={usahaId ?? ''}
                onChange={(e) => setUsahaId(Number(e.target.value))}
              >
                {usaha.map((u) => (
                  <option key={u.id} value={u.id}>
                    {u.nama}
                  </option>
                ))}
              </select>
            </label>
            <label className="space-y-1">
              <span className="text-sm font-medium">Mode</span>
              <select
                className="block rounded-md border bg-background px-3 py-2"
                value={mode}
                onChange={(e) => setMode(e.target.value as 'latihan' | 'ujian')}
              >
                <option value="latihan">Latihan</option>
                <option value="ujian">Ujian</option>
              </select>
            </label>
            <label className="flex-1 space-y-1">
              <span className="text-sm font-medium">Topik (opsional)</span>
              <Masukan value={topik} onChange={(e) => setTopik(e.target.value)} placeholder="mis. tanya harga dan jam buka" />
            </label>
            <label className="space-y-1">
              <span className="text-sm font-medium">Jumlah giliran</span>
              <Masukan type="number" min={1} max={10} value={giliran} onChange={(e) => setGiliran(Number(e.target.value))} className="w-24" />
            </label>
            <Tombol onClick={() => void mulai()} disabled={sibuk || !usahaId}>
              <Play className="mr-2 h-4 w-4" /> Mulai Sesi
            </Tombol>
          </div>
        </IsiKartu>
      </Kartu>

      <BagianJadwal usaha={usaha} />

      <div className="grid gap-6 lg:grid-cols-2">
        <Kartu>
          <KepalaKartu>
            <JudulKartu>Daftar Sesi</JudulKartu>
          </KepalaKartu>
          <IsiKartu className="space-y-2">
            {sesi.length === 0 ? (
              <KeadaanKosong judul="Belum ada sesi" deskripsi="Mulai sesi pertama lewat formulir di atas." />
            ) : (
              sesi.map((s) => (
                <button
                  key={s.id}
                  onClick={() => void muatDetail(s.id)}
                  className={`w-full rounded-lg border p-3 text-left text-sm ${detail?.id === s.id ? 'border-primary' : ''}`}
                >
                  <span className={`mr-2 rounded px-2 py-0.5 text-xs font-medium ${lencanaMode(s.mode)}`}>{s.mode}</span>
                  {s.jadwal_id !== null && s.jadwal_id !== undefined && (
                    <span className="mr-2 rounded bg-violet-100 px-2 py-0.5 text-xs font-medium text-violet-800 dark:bg-violet-900 dark:text-violet-200">
                      jadwal
                    </span>
                  )}
                  <span className="font-medium">{s.status}</span> · {formatWaktu(s.dibuat_pada)}
                  {s.topik && <span className="text-muted-foreground"> · {s.topik}</span>}
                  {s.mode === 'ujian' && s.skor !== null && s.skor !== undefined && (
                    <span className="block pt-1">
                      Skor <strong>{Math.round(s.skor)}</strong> — {s.lulus ? 'Lulus' : 'Tidak lulus'}
                    </span>
                  )}
                </button>
              ))
            )}
          </IsiKartu>
        </Kartu>

        <Kartu>
          <KepalaKartu>
            <JudulKartu>Detail Sesi</JudulKartu>
            {detail?.mode === 'ujian' && detail.skor !== null && detail.skor !== undefined && (
              <DeskripsiKartu>
                Skor ujian: <strong>{Math.round(detail.skor)}</strong> — {detail.lulus ? 'Lulus' : 'Tidak lulus'}
              </DeskripsiKartu>
            )}
          </KepalaKartu>
          <IsiKartu className="space-y-4">
            {!detail ? (
              <KeadaanKosong judul="Pilih sesi" deskripsi="Klik salah satu sesi untuk melihat transkrip dan penilaian juri." />
            ) : (
              <>
                {detail.status === 'berjalan' && <p className="text-sm text-muted-foreground">Sesi sedang berjalan… halaman ini menyegar otomatis.</p>}
                <div className="space-y-2">
                  {detail.pesan
                    .filter((p) => p.peran !== 'juri')
                    .map((p) => (
                      <div key={p.id} className={`flex ${p.peran === 'cs' ? 'justify-end' : 'justify-start'}`}>
                        <div
                          className={`max-w-[85%] rounded-2xl px-3 py-2 text-sm ${
                            p.peran === 'cs' ? 'bg-primary text-primary-foreground' : 'bg-muted'
                          }`}
                        >
                          <div className="mb-1 text-xs opacity-70">
                            {p.peran === 'cs' ? 'CS' : 'Siswa (pelanggan)'}
                            {p.skor_giliran !== null &&
                              p.skor_giliran !== undefined &&
                              ` · skor ${Math.round(p.skor_giliran)}`}
                          </div>
                          {p.isi}
                        </div>
                      </div>
                    ))}
                </div>
                {detail.ringkasan_juri && (
                  <div className="rounded-lg border border-dashed p-3 text-sm">
                    <div className="mb-1 font-medium">Penilaian Juri</div>
                    <p className="whitespace-pre-wrap text-muted-foreground">{detail.ringkasan_juri}</p>
                  </div>
                )}
                {detail.usulan.length > 0 && (
                  <div className="space-y-2">
                    <div className="font-medium">Usulan Koreksi Bank</div>
                    {detail.usulan.map((u) => (
                      <div key={u.id} className="rounded-lg border p-3 text-sm">
                        <div>
                          <strong>Pemicu:</strong> {u.pemicu}
                          {u.kata_unit && <span className="text-muted-foreground"> (unit: {u.kata_unit})</span>}
                        </div>
                        <div>
                          <strong>Jawaban:</strong> {u.jawaban}
                        </div>
                        <div className="pt-2">
                          {u.status === 'menunggu' ? (
                            <span className="flex gap-2">
                              <Tombol ukuran="sm" onClick={() => void putuskan(u.id, 'setujui')} disabled={sibuk}>
                                <Check className="mr-1 h-4 w-4" /> Setujui
                              </Tombol>
                              <Tombol ukuran="sm" varian="garis" onClick={() => void putuskan(u.id, 'tolak')} disabled={sibuk}>
                                <X className="mr-1 h-4 w-4" /> Tolak
                              </Tombol>
                            </span>
                          ) : (
                            <span className="text-muted-foreground">
                              {u.status === 'disetujui' ? 'Disetujui — sudah masuk bank jawaban.' : 'Ditolak.'}
                            </span>
                          )}
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </>
            )}
          </IsiKartu>
        </Kartu>
      </div>
    </div>
  )
}

function teksPola(j: JadwalLatihan) {
  return j.jenis === 'harian' ? `harian ${j.jam_harian ?? ''} WIB` : `tiap ${j.interval_jam ?? '?'} jam`
}

interface DrafJadwal {
  mode: 'latihan' | 'ujian'
  topik: string
  giliran: number
  jenis: 'interval' | 'harian'
  intervalJam: number
  jamHarian: string
}

function drafDari(j: JadwalLatihan): DrafJadwal {
  return {
    mode: j.mode,
    topik: j.topik ?? '',
    giliran: j.jumlah_giliran,
    jenis: j.jenis,
    intervalJam: j.interval_jam ?? 6,
    jamHarian: j.jam_harian ?? '07:00',
  }
}

function BagianJadwal({ usaha }: { usaha: Usaha[] }) {
  const [jadwal, setJadwal] = useState<JadwalLatihan[]>([])
  const [sibuk, setSibuk] = useState(false)
  const [editId, setEditId] = useState<number | null>(null)
  const [draf, setDraf] = useState<DrafJadwal>({
    mode: 'latihan',
    topik: '',
    giliran: 5,
    jenis: 'interval',
    intervalJam: 6,
    jamHarian: '07:00',
  })
  const [baru, setBaru] = useState<DrafJadwal & { usahaId: number | null }>({
    usahaId: null,
    mode: 'latihan',
    topik: '',
    giliran: 5,
    jenis: 'interval',
    intervalJam: 6,
    jamHarian: '07:00',
  })

  const muat = useCallback(async () => {
    try {
      const d = await minta<Daftar<JadwalLatihan>>('/api/jadwal-latihan?per_halaman=100')
      setJadwal(d.items)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Jadwal latihan tidak bisa dimuat')
    }
  }, [])

  useEffect(() => {
    void muat()
  }, [muat])

  const usahaIdBaru = baru.usahaId ?? usaha[0]?.id ?? null

  function badanDari(d: DrafJadwal) {
    return {
      mode: d.mode,
      topik: d.topik.trim() || null,
      jumlah_giliran: d.giliran,
      jenis: d.jenis,
      interval_jam: d.jenis === 'interval' ? d.intervalJam : null,
      jam_harian: d.jenis === 'harian' ? d.jamHarian : null,
    }
  }

  async function tambah() {
    if (!usahaIdBaru) return
    setSibuk(true)
    try {
      await minta('/api/jadwal-latihan', {
        method: 'POST',
        body: JSON.stringify({ usaha_id: usahaIdBaru, ...badanDari(baru) }),
      })
      toast.success('Jadwal latihan dibuat dan aktif.')
      setBaru((b) => ({ ...b, topik: '' }))
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Jadwal gagal dibuat')
    } finally {
      setSibuk(false)
    }
  }

  async function simpan(j: JadwalLatihan) {
    setSibuk(true)
    try {
      await minta(`/api/jadwal-latihan/${j.id}`, { method: 'PATCH', body: JSON.stringify(badanDari(draf)) })
      toast.success('Jadwal disimpan.')
      setEditId(null)
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Jadwal gagal disimpan')
    } finally {
      setSibuk(false)
    }
  }

  async function alihAktif(j: JadwalLatihan, aktif: boolean) {
    setSibuk(true)
    try {
      await minta(`/api/jadwal-latihan/${j.id}`, { method: 'PATCH', body: JSON.stringify({ aktif }) })
      toast.success(aktif ? 'Jadwal diaktifkan.' : 'Jadwal dinonaktifkan.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Status jadwal gagal diubah')
    } finally {
      setSibuk(false)
    }
  }

  async function hapus(j: JadwalLatihan) {
    setSibuk(true)
    try {
      await minta(`/api/jadwal-latihan/${j.id}`, { method: 'DELETE' })
      toast.success('Jadwal dihapus.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Jadwal gagal dihapus')
    } finally {
      setSibuk(false)
    }
  }

  const namaUsaha = (id: number) => usaha.find((u) => u.id === id)?.nama ?? `Usaha ${id}`

  function kolomPola(
    nilai: DrafJadwal,
    ubah: (d: DrafJadwal) => void,
    awalan: string,
  ) {
    return (
      <>
        <label className="space-y-1">
          <span className="text-sm font-medium">Mode</span>
          <select
            className="block rounded-md border bg-background px-3 py-2"
            value={nilai.mode}
            onChange={(e) => ubah({ ...nilai, mode: e.target.value as DrafJadwal['mode'] })}
          >
            <option value="latihan">Latihan</option>
            <option value="ujian">Ujian</option>
          </select>
        </label>
        <label className="flex-1 space-y-1">
          <span className="text-sm font-medium">Topik (opsional)</span>
          <Masukan value={nilai.topik} onChange={(e) => ubah({ ...nilai, topik: e.target.value })} placeholder="mis. tanya harga dan jam buka" />
        </label>
        <label className="space-y-1">
          <span className="text-sm font-medium">Jumlah giliran</span>
          <Masukan
            type="number"
            min={1}
            max={10}
            value={nilai.giliran}
            onChange={(e) => ubah({ ...nilai, giliran: Number(e.target.value) })}
            className="w-24"
          />
        </label>
        <label className="space-y-1">
          <span className="text-sm font-medium">Jenis jadwal</span>
          <select
            className="block rounded-md border bg-background px-3 py-2"
            value={nilai.jenis}
            onChange={(e) => ubah({ ...nilai, jenis: e.target.value as DrafJadwal['jenis'] })}
          >
            <option value="interval">Interval (tiap N jam)</option>
            <option value="harian">Harian (jam WIB)</option>
          </select>
        </label>
        {nilai.jenis === 'interval' ? (
          <label className="space-y-1">
            <span className="text-sm font-medium">Tiap berapa jam</span>
            <Masukan
              type="number"
              min={1}
              max={24}
              value={nilai.intervalJam}
              onChange={(e) => ubah({ ...nilai, intervalJam: Number(e.target.value) })}
              className="w-24"
              aria-label={`${awalan} interval jam`}
            />
          </label>
        ) : (
          <label className="space-y-1">
            <span className="text-sm font-medium">Jam terbit (WIB)</span>
            <Masukan
              type="time"
              value={nilai.jamHarian}
              onChange={(e) => ubah({ ...nilai, jamHarian: e.target.value })}
              className="w-32"
              aria-label={`${awalan} jam harian`}
            />
          </label>
        )}
      </>
    )
  }

  return (
    <Kartu>
      <KepalaKartu>
        <JudulKartu>
          <CalendarClock className="mr-2 inline h-5 w-5" /> Jadwal Latihan (24 Jam)
        </JudulKartu>
        <DeskripsiKartu>
          Sesi dibuat otomatis sesuai jadwal — tanpa menekan Mulai Sesi. Bila sesi sebelumnya masih berjalan,
          putaran itu dilewati agar sesi tidak menumpuk.
        </DeskripsiKartu>
      </KepalaKartu>
      <IsiKartu className="space-y-4">
        {jadwal.length === 0 ? (
          <KeadaanKosong judul="Belum ada jadwal" deskripsi="Tambahkan jadwal pertama lewat formulir di bawah." />
        ) : (
          <ul className="divide-y">
            {jadwal.map((j) => (
              <li key={j.id} className="py-3">
                {editId === j.id ? (
                  <form
                    className="flex flex-wrap items-end gap-3"
                    onSubmit={(e) => {
                      e.preventDefault()
                      void simpan(j)
                    }}
                  >
                    {kolomPola(draf, setDraf, 'edit')}
                    <Tombol type="submit" varian="garis" disabled={sibuk}>
                      <Save /> Simpan
                    </Tombol>
                    <Tombol type="button" varian="hantu" disabled={sibuk} onClick={() => setEditId(null)}>
                      Batal
                    </Tombol>
                  </form>
                ) : (
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div className="space-y-1 text-sm">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="font-medium">{namaUsaha(j.usaha_id)}</span>
                        <span className={`rounded px-2 py-0.5 text-xs font-medium ${lencanaMode(j.mode)}`}>{j.mode}</span>
                        {!j.aktif ? (
                          <Lencana warna="netral" ukuran="sm">
                            nonaktif
                          </Lencana>
                        ) : null}
                        {j.kegagalan_beruntun > 0 ? (
                          <Lencana warna="danger" ukuran="sm">
                            gagal {j.kegagalan_beruntun}× beruntun
                          </Lencana>
                        ) : null}
                      </div>
                      <div className="text-muted-foreground">
                        {teksPola(j)} · {j.jumlah_giliran} giliran
                        {j.topik && <> · topik: {j.topik}</>}
                      </div>
                      <div className="text-xs text-muted-foreground">
                        Terakhir jalan: {formatWaktu(j.terakhir_jalan_pada)} · Berikutnya: {formatWaktu(j.berikutnya_jalan_pada)}
                      </div>
                    </div>
                    <div className="flex flex-wrap gap-2">
                      <Tombol
                        type="button"
                        varian="garis"
                        disabled={sibuk}
                        onClick={() => {
                          setEditId(j.id)
                          setDraf(drafDari(j))
                        }}
                      >
                        <Pencil /> Edit
                      </Tombol>
                      {j.aktif ? (
                        <Tombol type="button" varian="garis" disabled={sibuk} onClick={() => void alihAktif(j, false)}>
                          <PowerOff /> Nonaktifkan
                        </Tombol>
                      ) : (
                        <Tombol type="button" varian="garis" disabled={sibuk} onClick={() => void alihAktif(j, true)}>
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
                          judul={`Hapus jadwal latihan ${teksPola(j)} untuk ${namaUsaha(j.usaha_id)}?`}
                          deskripsi="Jadwal DIHAPUS PERMANEN dan sesi otomatis berhenti dibuat. Sesi yang sudah terlanjur jalan tidak ikut terhapus. Untuk berhenti sementara, pakai Nonaktifkan."
                          labelLanjut="Hapus"
                          onLanjut={() => void hapus(j)}
                        />
                      </Konfirmasi>
                    </div>
                  </div>
                )}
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
          <label className="space-y-1">
            <span className="text-sm font-medium">Usaha</span>
            <select
              className="block rounded-md border bg-background px-3 py-2"
              value={usahaIdBaru ?? ''}
              onChange={(e) => setBaru((b) => ({ ...b, usahaId: Number(e.target.value) }))}
            >
              {usaha.map((u) => (
                <option key={u.id} value={u.id}>
                  {u.nama}
                </option>
              ))}
            </select>
          </label>
          {kolomPola(baru, (d) => setBaru((b) => ({ ...b, ...d })), 'baru')}
          <Tombol type="submit" disabled={sibuk || !usahaIdBaru}>
            Tambah Jadwal
          </Tombol>
        </form>
      </IsiKartu>
    </Kartu>
  )
}
