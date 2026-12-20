import { createFileRoute } from '@tanstack/react-router'
import { BookOpenText, Database, FileText, Languages, Plus, Power, PowerOff, Trash2 } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { TabDokumen } from '@/components/bank/tab-dokumen'
import { TabSinonim } from '@/components/bank/tab-sinonim'
import { TabSumberEkstrak } from '@/components/bank/tab-sumber-ekstrak'
import { KolomForm } from '@/components/form/kolom'
import { IsiKonfirmasi, KeadaanKosong, Konfirmasi, PemicuKonfirmasi } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { DaftarTab, IsiTab, PemicuTab, Tab } from '@/components/ui/lapisan'
import { Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import { type BankJawaban, type Daftar, type SumberData, type Usaha, minta } from '@/lib/wabot-api'

export const Route = createFileRoute('/_app/bank')({
  component: HalamanBank,
})

function HalamanBank() {
  const [usaha, setUsaha] = useState<Usaha[]>([])
  const [usahaId, setUsahaId] = useState<number | null>(null)
  const [bank, setBank] = useState<BankJawaban[]>([])
  const [sumber, setSumber] = useState<SumberData[]>([])
  const [pemicu, setPemicu] = useState('')
  const [jawaban, setJawaban] = useState('')
  const [kataUnit, setKataUnit] = useState('')
  const [namaSumber, setNamaSumber] = useState('')
  const [jenisSumber, setJenisSumber] = useState<'mcp' | 'http'>('http')
  const [urlSumber, setUrlSumber] = useState('')
  const [tokenSumber, setTokenSumber] = useState('')
  const [sibuk, setSibuk] = useState(false)

  const muat = useCallback(async () => {
    try {
      const u = await minta<Daftar<Usaha>>('/api/usaha?per_halaman=100')
      setUsaha(u.items)
      const aktif = usahaId ?? u.items[0]?.id ?? null
      setUsahaId(aktif)
      if (aktif) {
        const [b, s] = await Promise.all([
          minta<Daftar<BankJawaban>>(`/api/bank?usaha_id=${aktif}&per_halaman=100`),
          minta<Daftar<SumberData>>(`/api/sumber-data?usaha_id=${aktif}&per_halaman=100`),
        ])
        setBank(b.items)
        setSumber(s.items)
      }
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Bank jawaban tidak bisa dimuat')
    }
  }, [usahaId])

  useEffect(() => {
    void muat()
  }, [muat])

  async function tambahBank() {
    if (!usahaId || !pemicu.trim() || !jawaban.trim()) return
    setSibuk(true)
    try {
      await minta('/api/bank', {
        method: 'POST',
        body: JSON.stringify({ usaha_id: usahaId, pemicu: pemicu.trim(), jawaban: jawaban.trim(), kata_unit: kataUnit.trim() || null }),
      })
      setPemicu('')
      setJawaban('')
      setKataUnit('')
      toast.success('Entri bank ditambahkan.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menambah entri')
    } finally {
      setSibuk(false)
    }
  }

  async function tambahSumber() {
    if (!usahaId || !namaSumber.trim() || !urlSumber.trim()) return
    setSibuk(true)
    try {
      await minta('/api/sumber-data', {
        method: 'POST',
        body: JSON.stringify({ usaha_id: usahaId, nama: namaSumber.trim(), jenis: jenisSumber, url: urlSumber.trim(), token: tokenSumber || null }),
      })
      setNamaSumber('')
      setUrlSumber('')
      setTokenSumber('')
      toast.success('Sumber data ditambahkan.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menambah sumber')
    } finally {
      setSibuk(false)
    }
  }

  /** Nonaktifkan/Aktifkan: PATCH aktif — baris tetap tersimpan. */
  async function alihAktif(jalur: string, aktif: boolean) {
    setSibuk(true)
    try {
      await minta(jalur, { method: 'PATCH', body: JSON.stringify({ aktif }) })
      toast.success(aktif ? 'Diaktifkan.' : 'Dinonaktifkan.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal mengubah status')
    } finally {
      setSibuk(false)
    }
  }

  /** Hapus: DELETE — baris hilang permanen dari server. */
  async function hapus(jalur: string) {
    setSibuk(true)
    try {
      await minta(jalur, { method: 'DELETE' })
      toast.success('Dihapus permanen.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menghapus')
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

      <Tab defaultValue="bank">
        <DaftarTab>
          <PemicuTab value="bank">
            <BookOpenText /> Bank Jawaban
          </PemicuTab>
          <PemicuTab value="sumber">
            <Database /> Sumber Data
          </PemicuTab>
          <PemicuTab value="dokumen">
            <FileText /> Dokumen
          </PemicuTab>
          <PemicuTab value="sinonim">
            <Languages /> Sinonim
          </PemicuTab>
        </DaftarTab>

        <IsiTab value="bank">
      <Kartu>
        <KepalaKartu>
          <JudulKartu>
            <BookOpenText className="mr-2 inline h-5 w-5" /> Bank Jawaban
          </JudulKartu>
          <DeskripsiKartu>
            Pemicu dicocokkan dengan skor kemiripan ≥ 80%. Placeholder {'{{kunci}}'}, {'{{produk:x}}'}, dan {'{{layanan:x}}'} diisi
            live dari sumber data usaha; bila satu placeholder gagal diisi, jawaban bank dilewati dan pertanyaan diteruskan ke AI.
            Kata unit (opsional): jawaban hanya dipakai bila kata itu disebut pelanggan.
          </DeskripsiKartu>
        </KepalaKartu>
        <IsiKartu className="space-y-4">
          {bank.length === 0 ? (
            <KeadaanKosong judul="Bank masih kosong" deskripsi="Tambahkan entri pertama di bawah." />
          ) : (
            bank.map((b) => (
              <div key={b.id} className="rounded-lg border p-3">
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <div className="font-medium">{b.pemicu}</div>
                    <div className="text-sm text-muted-foreground">{b.jawaban}</div>
                    <div className="text-xs text-muted-foreground">
                      unit: {b.kata_unit ?? '—'} · {b.aktif ? 'aktif' : 'nonaktif'}
                    </div>
                  </div>
                  <div className="flex gap-1">
                    {b.aktif ? (
                      <Konfirmasi>
                        <PemicuKonfirmasi asChild>
                          <Tombol ukuran="sm" varian="garis" disabled={sibuk}>
                            <PowerOff className="h-4 w-4" />
                          </Tombol>
                        </PemicuKonfirmasi>
                        <IsiKonfirmasi
                          judul={`Nonaktifkan entri "${b.pemicu}"?`}
                          deskripsi="Entri bank ini tidak lagi dipakai auto-reply. Entri tetap tersimpan — aktifkan lagi kapan saja dari halaman ini."
                          labelLanjut="Nonaktifkan"
                          onLanjut={() => void alihAktif(`/api/bank/${b.id}`, false)}
                        />
                      </Konfirmasi>
                    ) : (
                      <Tombol ukuran="sm" varian="garis" disabled={sibuk} onClick={() => void alihAktif(`/api/bank/${b.id}`, true)}>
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
                        judul={`Hapus entri "${b.pemicu}" secara permanen?`}
                        deskripsi="Entri bank DIHAPUS PERMANEN dari server dan tidak bisa dikembalikan. Untuk berhenti sementara, pakai Nonaktifkan."
                        labelLanjut="Hapus"
                        onLanjut={() => void hapus(`/api/bank/${b.id}`)}
                      />
                    </Konfirmasi>
                  </div>
                </div>
              </div>
            ))
          )}
          <div className="grid gap-3 md:grid-cols-3">
            <KolomForm id="bank-1" label="Pemicu">
              <Masukan value={pemicu} onChange={(e) => setPemicu(e.target.value)} placeholder="harga cuci mobil berapa" />
            </KolomForm>
            <KolomForm id="bank-2" label="Jawaban">
              <Masukan value={jawaban} onChange={(e) => setJawaban(e.target.value)} placeholder="Mulai {{harga_cuci}} kak" />
            </KolomForm>
            <KolomForm id="bank-3" label="Kata unit (opsional)">
              <Masukan value={kataUnit} onChange={(e) => setKataUnit(e.target.value)} placeholder="mobil" />
            </KolomForm>
          </div>
          <Tombol onClick={() => void tambahBank()} disabled={sibuk || !pemicu.trim() || !jawaban.trim()}>
            <Plus className="mr-1 h-4 w-4" /> Tambah entri
          </Tombol>
        </IsiKartu>
      </Kartu>

        </IsiTab>

        <IsiTab value="sumber">
      <Kartu>
        <KepalaKartu>
          <JudulKartu>
            <Database className="mr-2 inline h-5 w-5" /> Sumber Data Live
          </JudulKartu>
          <DeskripsiKartu>
            Jenis MCP: JSON-RPC tools/call (nama tool = kunci placeholder). Jenis HTTP: GET url?kunci=… membalas JSON {'{ "nilai": "…" }'}.
            Token hanya tampil tersamar.
          </DeskripsiKartu>
        </KepalaKartu>
        <IsiKartu className="space-y-4">
          {sumber.map((s) => (
            <div key={s.id} className="flex items-start justify-between gap-2 rounded-lg border p-3">
              <div>
                <div className="font-medium">{s.nama}</div>
                <div className="text-sm text-muted-foreground">
                  {s.jenis === 'dokumen' ? 'dokumen (internal — fakta hasil ekstrak)' : `${s.jenis} · ${s.url}`} ·
                  token: {s.token ?? '—'} · {s.aktif ? 'aktif' : 'nonaktif'}
                </div>
              </div>
              <div className="flex gap-1">
                {s.aktif ? (
                  <Konfirmasi>
                    <PemicuKonfirmasi asChild>
                      <Tombol ukuran="sm" varian="garis" disabled={sibuk}>
                        <PowerOff className="h-4 w-4" />
                      </Tombol>
                    </PemicuKonfirmasi>
                    <IsiKonfirmasi
                      judul={`Nonaktifkan sumber "${s.nama}"?`}
                      deskripsi="Placeholder yang bergantung pada sumber ini akan gagal diisi dan jawaban bank dilewati ke AI. Sumber tetap tersimpan — aktifkan lagi kapan saja dari halaman ini."
                      labelLanjut="Nonaktifkan"
                      onLanjut={() => void alihAktif(`/api/sumber-data/${s.id}`, false)}
                    />
                  </Konfirmasi>
                ) : (
                  <Tombol ukuran="sm" varian="garis" disabled={sibuk} onClick={() => void alihAktif(`/api/sumber-data/${s.id}`, true)}>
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
                    judul={`Hapus sumber "${s.nama}" secara permanen?`}
                    deskripsi="Sumber data DIHAPUS PERMANEN dari server dan tidak bisa dikembalikan. Placeholder yang bergantung pada sumber ini akan gagal diisi. Untuk berhenti sementara, pakai Nonaktifkan."
                    labelLanjut="Hapus"
                    onLanjut={() => void hapus(`/api/sumber-data/${s.id}`)}
                  />
                </Konfirmasi>
              </div>
            </div>
          ))}
          <div className="grid gap-3 md:grid-cols-4">
            <KolomForm id="bank-4" label="Nama">
              <Masukan value={namaSumber} onChange={(e) => setNamaSumber(e.target.value)} placeholder="Laundry" />
            </KolomForm>
            <KolomForm id="bank-5" label="Jenis">
              <select
                className="w-full rounded-md border bg-background px-3 py-2"
                value={jenisSumber}
                onChange={(e) => setJenisSumber(e.target.value as 'mcp' | 'http')}
              >
                <option value="http">HTTP</option>
                <option value="mcp">MCP</option>
              </select>
            </KolomForm>
            <KolomForm id="bank-6" label="URL">
              <Masukan value={urlSumber} onChange={(e) => setUrlSumber(e.target.value)} placeholder="https://…" />
            </KolomForm>
            <KolomForm id="bank-7" label="Token (opsional)">
              <Masukan type="password" value={tokenSumber} onChange={(e) => setTokenSumber(e.target.value)} />
            </KolomForm>
          </div>
          <Tombol onClick={() => void tambahSumber()} disabled={sibuk || !namaSumber.trim() || !urlSumber.trim()}>
            <Plus className="mr-1 h-4 w-4" /> Tambah sumber
          </Tombol>
        </IsiKartu>
      </Kartu>
          <TabSumberEkstrak usahaId={usahaId} />
        </IsiTab>

        <IsiTab value="dokumen">
          <TabDokumen usahaId={usahaId} />
        </IsiTab>

        <IsiTab value="sinonim">
          <TabSinonim usahaId={usahaId} />
        </IsiTab>
      </Tab>
    </div>
  )
}
