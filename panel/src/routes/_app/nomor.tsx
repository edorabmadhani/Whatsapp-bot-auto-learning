import { createFileRoute } from '@tanstack/react-router'
import { KeyRound, Pencil, Phone, PlugZap, Plus, Save, Trash2, Unplug } from 'lucide-react'
import qrcode from 'qrcode-generator'
import { useCallback, useEffect, useMemo, useState } from 'react'
import { toast } from 'sonner'
import { KolomForm } from '@/components/form/kolom'
import { PemilihUsahaMulti } from '@/components/form/pemilih-usaha-multi'
import { IsiKonfirmasi, KeadaanKosong, Konfirmasi } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { Sakelar } from '@/components/ui/kendali'
import { Lencana } from '@/components/ui/lencana'
import { Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import {
  type Daftar,
  type Nomor,
  type SetelanWabot,
  type StatusUnofficial,
  type Usaha,
  minta,
} from '@/lib/wabot-api'

function svgQr(teks: string): string {
  const qr = qrcode(0, 'M')
  qr.addData(teks)
  qr.make()
  return qr.createSvgTag({ cellSize: 4, margin: 12, scalable: true })
}

const STATUS_AKTIF = new Set(['qr', 'reconnecting', 'slow-retry'])

// Status yang menawarkan Sambungkan ulang: sesi tidak hidup, mulai lagi
// memakai alur tautan yang sama (kredensial sah -> connected tanpa QR;
// tidak sah/hilang -> jatuh ke QR pairing).
const STATUS_SAMBUNG = new Set([
  'terputus',
  'needs-manual',
  'qr',
  'reconnecting',
  'slow-retry',
  'belum-terhubung',
])

function SakelarAktif({
  n,
  sibuk,
  onUbah,
}: {
  n: Nomor
  sibuk?: boolean
  onUbah: (id: number, patch: Partial<Nomor>) => Promise<void>
}) {
  return (
    <div className="space-y-1">
      <label className="flex items-center gap-2 text-sm">
        <Sakelar
          checked={n.aktif}
          disabled={sibuk}
          onCheckedChange={(v) => void onUbah(n.id, { aktif: v })}
        />
        Aktif menerima chat
      </label>
      {!n.aktif ? (
        <p className="text-xs text-muted-foreground">
          Nonaktif — chat masuk dicatat tapi tidak dibalas otomatis.
        </p>
      ) : null}
    </div>
  )
}

function BarisUnofficial({
  n,
  usaha,
  modeMulti,
  sibuk,
  onSegar,
  onPutus,
  onHapus,
  onSambung,
  onUbah,
}: {
  n: Nomor
  usaha: Usaha[]
  modeMulti: boolean
  sibuk?: boolean
  onSegar: () => Promise<void>
  onPutus: (nomor: string) => Promise<void>
  onHapus: (n: Nomor) => Promise<void>
  onSambung: (nomor: string) => Promise<StatusUnofficial>
  onUbah: (id: number, patch: Partial<Nomor>) => Promise<void>
}) {
  const [status, setStatus] = useState(n.status)
  const [qr, setQr] = useState<string | null>(null)
  const [kode, setKode] = useState<string | null>(null)
  const [sibukKode, setSibukKode] = useState(false)
  const [sibukSambung, setSibukSambung] = useState(false)
  const [konfirmasi, setKonfirmasi] = useState<'putus' | 'hapus' | null>(null)

  useEffect(() => {
    if (!STATUS_AKTIF.has(status)) return
    let batal = false
    const id = setInterval(async () => {
      try {
        const s = await minta<StatusUnofficial>(`/api/nomor/unofficial/${n.nomor}/status`)
        if (batal) return
        setStatus(s.status)
        setQr(s.qr)
        if (s.pairing_code) setKode(s.pairing_code)
        if (!STATUS_AKTIF.has(s.status)) void onSegar()
      } catch {
        /* gateway/panel sesaat tidak terjangkau — polling berikutnya mencoba lagi */
      }
    }, 3000)
    return () => {
      batal = true
      clearInterval(id)
    }
  }, [status, n.nomor, onSegar])

  const svg = useMemo(
    () => (qr ? `data:image/svg+xml;utf8,${encodeURIComponent(svgQr(qr))}` : null),
    [qr],
  )

  async function sambung() {
    setSibukSambung(true)
    try {
      const s = await onSambung(n.nomor)
      setStatus(s.status)
      setQr(s.qr)
      if (s.pairing_code) setKode(s.pairing_code)
      toast.success(
        s.status === 'connected'
          ? 'Nomor tersambung lagi dari kredensial tersimpan — tanpa QR.'
          : 'Penautan dimulai — pindai QR bila tampil.',
      )
      if (!STATUS_AKTIF.has(s.status)) void onSegar()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal menyambungkan ulang')
    } finally {
      setSibukSambung(false)
    }
  }

  function jalankanKonfirmasi() {
    const jenis = konfirmasi
    setKonfirmasi(null)
    if (jenis === 'putus') void onPutus(n.nomor)
    else if (jenis === 'hapus') void onHapus(n)
  }

  async function mintaKode() {
    setSibukKode(true)
    try {
      const s = await minta<StatusUnofficial>(`/api/nomor/unofficial/${n.nomor}/kode`, {
        method: 'POST',
        body: JSON.stringify({}),
      })
      setKode(s.pairing_code)
      toast.success('Kode pairing dibuat — segera masukkan di WhatsApp.')
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Kode pairing gagal dibuat')
    } finally {
      setSibukKode(false)
    }
  }

  return (
    <li className="space-y-3 py-4">
      <div className="flex flex-wrap items-center gap-2">
        <p className="text-sm font-semibold">{n.nomor}</p>
        <Lencana warna="warning">Unofficial (Baileys)</Lencana>
        <Lencana warna={status === 'connected' ? 'primary' : status === 'needs-manual' ? 'danger' : 'warning'}>
          {status}
        </Lencana>
        {n.label ? <span className="text-xs text-muted-foreground">{n.label}</span> : null}
      </div>
      {status === 'qr' ? (
        <div className="flex flex-wrap items-start gap-4">
          {svg ? (
            <img src={svg} alt="QR penautan WhatsApp" className="w-44 shrink-0 rounded-md bg-white p-1" />
          ) : (
            <p className="text-sm text-muted-foreground">Menyiapkan QR…</p>
          )}
          <div className="space-y-2">
            <p className="max-w-sm text-sm text-muted-foreground">
              Pindai QR ini dari WhatsApp di ponsel nomor tersebut (Perangkat tertaut → Tautkan
              perangkat). QR diperbarui otomatis.
            </p>
            {kode ? (
              <p className="text-sm">
                Kode pairing: <span className="font-mono text-base font-bold tracking-widest">{kode}</span>
              </p>
            ) : (
              <Tombol type="button" varian="garis" ukuran="sm" disabled={sibukKode} onClick={() => void mintaKode()}>
                <KeyRound /> Minta kode pairing
              </Tombol>
            )}
          </div>
        </div>
      ) : null}
      {status === 'needs-manual' ? (
        <p className="max-w-md text-sm text-destructive">
          Nomor ini butuh tindakan manual (sesi ditolak WhatsApp atau digantikan perangkat lain).
          Klik Sambungkan ulang untuk menautkan lagi — QR baru tampil bila sesi lama sudah tidak
          berlaku.
        </p>
      ) : null}
      {status === 'connected' && !n.aktif ? (
        <p className="max-w-md text-sm text-muted-foreground">
          Nomor sudah terhubung tapi belum aktif. Aktifkan sakelar di bawah untuk mulai menerima
          &amp; membalas chat.
        </p>
      ) : null}
      {modeMulti ? (
        <div className="max-w-xs">
          <KolomForm id={`nomor-usaha-${n.id}`} label="Usaha">
            <PemilihUsahaMulti
              id={`nomor-usaha-${n.id}`}
              usaha={usaha}
              terpilih={n.usaha ?? []}
              disabled={sibuk}
              onUbah={(usahaIds, usahaUtamaId) =>
                void onUbah(n.id, { usaha_ids: usahaIds, usaha_utama_id: usahaUtamaId })
              }
            />
          </KolomForm>
        </div>
      ) : (
        <p className="text-xs text-muted-foreground">Usaha: {n.usaha_nama ?? 'Utama'}</p>
      )}
      <SakelarAktif n={n} sibuk={sibuk} onUbah={onUbah} />
      {/* Tiga aksi terpisah & sadar-status: Putuskan (sesi berhenti,
          kredensial tetap) / Sambungkan ulang / Hapus (permanen, merah,
          terpisah di kanan dengan dialog peringatan). */}
      <div className="flex flex-wrap items-center gap-2">
        {status === 'connected' ? (
          <Tombol type="button" varian="garis" ukuran="sm" disabled={sibuk} onClick={() => setKonfirmasi('putus')}>
            <Unplug /> Putuskan
          </Tombol>
        ) : null}
        {STATUS_SAMBUNG.has(status) ? (
          <Tombol
            type="button"
            varian="garis"
            ukuran="sm"
            disabled={sibuk || sibukSambung}
            onClick={() => void sambung()}
          >
            <PlugZap /> Sambungkan ulang
          </Tombol>
        ) : null}
        <Tombol
          type="button"
          varian="bahaya"
          ukuran="sm"
          className="ml-auto"
          disabled={sibuk}
          onClick={() => setKonfirmasi('hapus')}
        >
          <Trash2 /> Hapus
        </Tombol>
      </div>
      <Konfirmasi open={konfirmasi !== null} onOpenChange={(buka) => { if (!buka) setKonfirmasi(null) }}>
        {konfirmasi === 'putus' ? (
          <IsiKonfirmasi
            judul={`Putuskan nomor ${n.nomor}?`}
            deskripsi="Sesi WhatsApp di gateway dihentikan, tetapi kredensial TETAP tersimpan — nomor bisa disambungkan ulang tanpa QR selama kredensial masih sah. Baris nomor dan riwayat percakapan tidak berubah."
            labelLanjut="Putuskan"
            bahaya={false}
            onLanjut={jalankanKonfirmasi}
          />
        ) : konfirmasi === 'hapus' ? (
          <IsiKonfirmasi
            judul={`Hapus nomor ${n.nomor}?`}
            deskripsi={
              n.punya_percakapan
                ? 'Sesi dan kredensial nomor ini di gateway DIHAPUS PERMANEN dan tidak bisa dikembalikan — penautan ulang butuh QR baru. Nomor ini punya riwayat percakapan, jadi barisnya TIDAK hilang: ditandai terputus dan riwayatnya dipertahankan.'
                : 'Sesi dan kredensial nomor ini di gateway DIHAPUS PERMANEN, dan baris nomor ini hilang dari panel. Tindakan ini tidak bisa dibatalkan — penautan ulang butuh QR baru.'
            }
            labelLanjut="Hapus"
            onLanjut={jalankanKonfirmasi}
          />
        ) : null}
      </Konfirmasi>
    </li>
  )
}

export const Route = createFileRoute('/_app/nomor')({
  component: HalamanNomor,
})

function BarisNomor({
  n,
  usaha,
  modeMulti,
  sibuk,
  onUbah,
}: {
  n: Nomor
  usaha: Usaha[]
  modeMulti: boolean
  sibuk: boolean
  onUbah: (id: number, patch: Partial<Nomor>) => Promise<void>
}) {
  const [label, setLabel] = useState(n.label ?? '')
  const [editLabel, setEditLabel] = useState(false)
  return (
    <li className="space-y-3 py-4">
      <div className="flex flex-wrap items-center gap-2">
        <p className="text-sm font-semibold">{n.nomor}</p>
        <Lencana warna={n.jalur === 'official' ? 'success' : 'warning'}>
          {n.jalur === 'official' ? 'Official (Kirim)' : 'Unofficial (Baileys)'}
        </Lencana>
        <Lencana warna={n.status === 'terhubung' ? 'primary' : 'danger'}>{n.status}</Lencana>
        {n.dipakai_sistem_lama ? <Lencana warna="warning">Masih dipakai sistem lama</Lencana> : null}
      </div>
      <div className="flex flex-wrap items-end gap-4">
        {modeMulti ? (
          <KolomForm id={`nomor-usaha-${n.id}`} label="Usaha">
            <PemilihUsahaMulti
              id={`nomor-usaha-${n.id}`}
              usaha={usaha}
              terpilih={n.usaha ?? []}
              disabled={sibuk}
              onUbah={(usahaIds, usahaUtamaId) =>
                void onUbah(n.id, { usaha_ids: usahaIds, usaha_utama_id: usahaUtamaId })
              }
            />
          </KolomForm>
        ) : (
          <p className="text-xs text-muted-foreground">Usaha: {n.usaha_nama ?? 'Utama'}</p>
        )}
        {editLabel ? (
          <form
            className="flex items-end gap-2"
            onSubmit={(e) => {
              e.preventDefault()
              void onUbah(n.id, { label }).then(() => setEditLabel(false))
            }}
          >
            <KolomForm id={`nomor-label-${n.id}`} label="Label">
              <Masukan
                id={`nomor-label-${n.id}`}
                placeholder="mis. CS Utama"
                value={label}
                onChange={(e) => setLabel(e.target.value)}
                autoFocus
              />
            </KolomForm>
            <Tombol type="submit" varian="garis" ukuran="sm" disabled={sibuk}>
              <Save /> Simpan
            </Tombol>
            <Tombol
              type="button"
              varian="hantu"
              ukuran="sm"
              disabled={sibuk}
              onClick={() => {
                setLabel(n.label ?? '')
                setEditLabel(false)
              }}
            >
              Batal
            </Tombol>
          </form>
        ) : (
          <div className="flex items-end gap-2">
            <KolomForm id={`nomor-label-tampil-${n.id}`} label="Label">
              <p className="flex h-10 items-center text-sm">{n.label ?? '—'}</p>
            </KolomForm>
            <Tombol
              type="button"
              varian="garis"
              ukuran="sm"
              disabled={sibuk}
              onClick={() => {
                setLabel(n.label ?? '')
                setEditLabel(true)
              }}
            >
              <Pencil /> Edit
            </Tombol>
          </div>
        )}
        <label className="flex items-center gap-2 pb-1 text-sm">
          <Sakelar
            checked={n.dipakai_sistem_lama}
            onCheckedChange={(v) => void onUbah(n.id, { dipakai_sistem_lama: v })}
          />
          Dipakai sistem lama
        </label>
        <div className="pb-1">
          <SakelarAktif n={n} sibuk={sibuk} onUbah={onUbah} />
        </div>
      </div>
    </li>
  )
}

function HalamanNomor() {
  const [setelan, setSetelan] = useState<SetelanWabot | null>(null)
  const [daftar, setDaftar] = useState<Nomor[]>([])
  const [usaha, setUsaha] = useState<Usaha[]>([])
  const [sibuk, setSibuk] = useState(false)
  const [nomorBaru, setNomorBaru] = useState('')

  const muat = useCallback(async () => {
    try {
      const [s, n, u] = await Promise.all([
        minta<SetelanWabot>('/api/pengaturan'),
        minta<Daftar<Nomor>>('/api/nomor?per_halaman=100'),
        minta<Daftar<Usaha>>('/api/usaha?per_halaman=100'),
      ])
      setSetelan(s)
      setDaftar(n.items)
      setUsaha(u.items)
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Nomor tidak bisa dimuat')
    }
  }, [])

  useEffect(() => {
    void muat()
  }, [muat])

  async function tautkan(e: React.FormEvent) {
    e.preventDefault()
    const nomor = nomorBaru.replace(/\D/g, '')
    if (!nomor) return
    setSibuk(true)
    try {
      await minta<StatusUnofficial>('/api/nomor/unofficial', {
        method: 'POST',
        body: JSON.stringify({ nomor }),
      })
      toast.success('Penautan dimulai — pindai QR yang tampil di daftar nomor.')
      setNomorBaru('')
      await muat()
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Penautan gagal dimulai')
    } finally {
      setSibuk(false)
    }
  }

  async function putus(nomor: string) {
    setSibuk(true)
    try {
      await minta(`/api/nomor/unofficial/${nomor}/putus`, {
        method: 'POST',
        body: JSON.stringify({}),
      })
      toast.success('Nomor diputuskan — kredensial tersimpan, bisa disambungkan ulang.')
      await muat()
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Gagal memutuskan nomor')
    } finally {
      setSibuk(false)
    }
  }

  async function hapus(n: Nomor) {
    setSibuk(true)
    try {
      await minta(`/api/nomor/unofficial/${n.nomor}`, { method: 'DELETE' })
      toast.success(
        n.punya_percakapan
          ? 'Sesi & kredensial dihapus — baris ditandai terputus, riwayat dipertahankan.'
          : 'Nomor dihapus permanen dari gateway & panel.',
      )
      await muat()
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Gagal menghapus nomor')
    } finally {
      setSibuk(false)
    }
  }

  async function sambung(nomor: string): Promise<StatusUnofficial> {
    return minta<StatusUnofficial>('/api/nomor/unofficial', {
      method: 'POST',
      body: JSON.stringify({ nomor }),
    })
  }

  async function ubah(id: number, patch: Partial<Nomor>) {
    setSibuk(true)
    try {
      await minta(`/api/nomor/${id}`, { method: 'PATCH', body: JSON.stringify(patch) })
      toast.success('Nomor diperbarui.')
      await muat()
    } catch (e) {
      toast.error(e instanceof Error ? e.message : 'Gagal memperbarui nomor')
    } finally {
      setSibuk(false)
    }
  }

  if (!setelan) {
    return (
      <Kartu>
        <IsiKartu>Memuat nomor…</IsiKartu>
      </Kartu>
    )
  }

  const official = daftar.filter((n) => n.jalur === 'official')
  const unofficial = daftar.filter((n) => n.jalur === 'unofficial')

  return (
    <div className="space-y-4">
      <Kartu>
        <KepalaKartu>
          <div>
            <JudulKartu>Nomor official (Kirim)</JudulKartu>
            <DeskripsiKartu>
              Muncul otomatis dari koneksi Kirim di Pengaturan. Tempelkan ke usaha dan beri label di sini.
            </DeskripsiKartu>
          </div>
        </KepalaKartu>
        <IsiKartu>
          {official.length === 0 ? (
            <KeadaanKosong
              judul="Belum ada nomor official"
              deskripsi="Tambahkan API key Kirim di Pengaturan WaBotLearning — nomornya akan muncul di sini."
              ikon={Phone}
            />
          ) : (
            <ul className="divide-y">
              {official.map((n) => (
                <BarisNomor key={n.id} n={n} usaha={usaha} modeMulti={setelan.mode_usaha === 'multi'} sibuk={sibuk} onUbah={ubah} />
              ))}
            </ul>
          )}
        </IsiKartu>
      </Kartu>

      {setelan.mode_jalur !== 'cloud' ? (
        <Kartu>
          <KepalaKartu>
            <div>
              <JudulKartu>Nomor unofficial (Baileys)</JudulKartu>
              <DeskripsiKartu>Ditautkan lewat QR atau kode pairing dari gateway WaBotLearning.</DeskripsiKartu>
            </div>
          </KepalaKartu>
          <IsiKartu>
            <form className="mb-2 flex flex-wrap items-end gap-2" onSubmit={(e) => void tautkan(e)}>
              <KolomForm id="nomor-baru-unofficial" label="Nomor WhatsApp baru">
                <Masukan
                  id="nomor-baru-unofficial"
                  placeholder="62812xxxxxxx"
                  inputMode="numeric"
                  value={nomorBaru}
                  onChange={(e) => setNomorBaru(e.target.value)}
                />
              </KolomForm>
              <Tombol type="submit" ukuran="sm" disabled={sibuk || !nomorBaru.trim()}>
                <Plus /> Tautkan nomor
              </Tombol>
            </form>
            <p className="mb-2 text-xs text-muted-foreground">
              Nomor yang baru ditautkan mulai nonaktif — chat masuk hanya dicatat, belum dibalas
              otomatis, sampai sakelar “Aktif menerima chat” dinyalakan.
            </p>
            {unofficial.length === 0 ? (
              <KeadaanKosong
                judul="Belum ada nomor unofficial"
                deskripsi="Isi nomor di atas lalu klik Tautkan nomor — QR penautan akan tampil di sini."
                ikon={Phone}
              />
            ) : (
              <ul className="divide-y">
                {unofficial.map((n) => (
                  <BarisUnofficial
                    key={`${n.id}-${n.status}`}
                    n={n}
                    usaha={usaha}
                    modeMulti={setelan.mode_usaha === 'multi'}
                    sibuk={sibuk}
                    onSegar={muat}
                    onPutus={putus}
                    onHapus={hapus}
                    onSambung={sambung}
                    onUbah={ubah}
                  />
                ))}
              </ul>
            )}
          </IsiKartu>
        </Kartu>
      ) : null}
    </div>
  )
}
