import { createFileRoute } from '@tanstack/react-router'
import { ShieldCheck } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { toast } from 'sonner'
import { KepalaHalaman } from '@/components/layout/kepala-halaman'
import { LencanaStatusTenant, formatTanggal, tampilGalat } from '@/components/saas/umum'
import { PlatformAudit } from '@/components/saas/platform-audit'
import { KeadaanKosong } from '@/components/ui/keadaan'
import { DeskripsiKartu, IsiKartu, JudulKartu, Kartu, KepalaKartu } from '@/components/ui/kartu'
import { AreaTeks, Masukan } from '@/components/ui/masukan'
import { Tombol } from '@/components/ui/tombol'
import { useAuth } from '@/lib/auth'
import {
  type BarisAudit,
  type Daftar,
  type PaketInfo,
  type PenggunaPlatform,
  type RingkasanPlatform,
  type SetelanPendaftaran,
  type TenantPlatform,
  formatWaktu,
  minta,
} from '@/lib/ultiwa-api'

export const Route = createFileRoute('/_app/platform')({
  component: HalamanPlatform,
})

const STATUS = ['trial', 'aktif', 'tunggakan', 'ditangguhkan'] as const
type SaringanPengguna = 'semua' | 'menunggu' | 'belum' | 'superadmin' | 'ditangguhkan'

function rupiah(n: number): string {
  return `Rp${n.toLocaleString('id-ID')}`
}

function Kpi({ label, nilai, catatan }: { label: string; nilai: string; catatan?: string }) {
  return (
    <Kartu>
      <IsiKartu className="space-y-1 py-3">
        <p className="text-xs font-medium text-muted-foreground">{label}</p>
        <p className="text-2xl font-bold">{nilai}</p>
        {catatan ? <p className="text-xs text-muted-foreground">{catatan}</p> : null}
      </IsiKartu>
    </Kartu>
  )
}

function GalatBagian({ pesan }: { pesan?: string }) {
  if (!pesan) return null
  return <p className="text-sm text-danger">Bagian ini gagal dimuat: {pesan}. Bagian lain tetap tampil.</p>
}

function HalamanPlatform() {
  const { pengguna, memuat } = useAuth()
  const [ringkasan, setRingkasan] = useState<RingkasanPlatform | null>(null)
  const [tenant, setTenant] = useState<TenantPlatform[]>([])
  const [paket, setPaket] = useState<PaketInfo[]>([])
  const [jatuhTempo, setJatuhTempo] = useState<TenantPlatform[]>([])
  const [pendaftaran, setPendaftaran] = useState<SetelanPendaftaran | null>(null)
  const [mode, setMode] = useState<'undangan' | 'terbuka'>('undangan')
  const [allowlist, setAllowlist] = useState('')
  const [audit, setAudit] = useState<BarisAudit[]>([])
  const [cari, setCari] = useState('')
  const [penggunaTerdaftar, setPenggunaTerdaftar] = useState<PenggunaPlatform[]>([])
  const [cariPengguna, setCariPengguna] = useState('')
  const [saringan, setSaringan] = useState<SaringanPengguna>('semua')
  const [harga, setHarga] = useState<Record<number, string>>({})
  const [galat, setGalat] = useState<Record<string, string>>({})
  const [sibuk, setSibuk] = useState(false)

  const adalahPlatform = Boolean(pengguna?.superadmin_platform)

  // Muat per bagian: satu endpoint gagal tidak mengosongkan seluruh halaman.
  const muat = useCallback(async () => {
    if (!adalahPlatform) return
    const bagian: [string, Promise<unknown>, (v: never) => void][] = [
      ['ringkasan', minta<RingkasanPlatform>('/api/platform/ringkasan'), (v) => setRingkasan(v)],
      [
        'tenant',
        minta<Daftar<TenantPlatform>>('/api/platform/tenant?per_halaman=100'),
        (v: Daftar<TenantPlatform>) => setTenant(v.items),
      ],
      [
        'paket',
        minta<{ items: PaketInfo[] }>('/api/platform/paket'),
        (v: { items: PaketInfo[] }) => {
          setPaket(v.items)
          setHarga(Object.fromEntries(v.items.map((p) => [p.id, p.harga_bulanan?.toString() ?? ''])))
        },
      ],
      [
        'jatuhTempo',
        minta<{ items: TenantPlatform[] }>('/api/platform/jatuh-tempo?hari=30'),
        (v: { items: TenantPlatform[] }) => setJatuhTempo(v.items),
      ],
      [
        'pendaftaran',
        minta<SetelanPendaftaran>('/api/platform/pendaftaran'),
        (v: SetelanPendaftaran) => {
          setPendaftaran(v)
          setMode(v.mode)
          setAllowlist(v.email_diizinkan.join('\n'))
        },
      ],
      ['audit', minta<{ items: BarisAudit[] }>('/api/platform/audit'), (v: { items: BarisAudit[] }) => setAudit(v.items)],
      [
        'pengguna',
        minta<Daftar<PenggunaPlatform>>('/api/platform/pengguna?per_halaman=100'),
        (v: Daftar<PenggunaPlatform>) => setPenggunaTerdaftar(v.items),
      ],
    ]
    const hasil = await Promise.allSettled(bagian.map((b) => b[1]))
    const galatBaru: Record<string, string> = {}
    hasil.forEach((h, i) => {
      const [nama, , terapkan] = bagian[i]!
      if (h.status === 'fulfilled') terapkan(h.value as never)
      else galatBaru[nama] = h.reason instanceof Error ? h.reason.message : 'galat tidak dikenal'
    })
    setGalat(galatBaru)
  }, [adalahPlatform])

  useEffect(() => {
    void muat()
  }, [muat])

  async function ubahTenant(t: TenantPlatform, isi: Record<string, unknown>, pesan: string) {
    setSibuk(true)
    try {
      await minta(`/api/platform/tenant/${t.usaha_id}`, { method: 'PATCH', body: JSON.stringify(isi) })
      toast.success(pesan)
      await muat()
    } catch (e) {
      tampilGalat(e, 'Tenant gagal diubah')
    } finally {
      setSibuk(false)
    }
  }

  async function buatInvoice(t: TenantPlatform) {
    setSibuk(true)
    try {
      const inv = await minta<{ nomor: string; jumlah: number | null }>('/api/platform/invoice', {
        method: 'POST',
        body: JSON.stringify({ usaha_id: t.usaha_id, hari: 30 }),
      })
      toast.success(
        `Invoice ${inv.nomor} dibuat untuk ${t.nama}${inv.jumlah == null ? ' (jumlah belum ada — harga paket belum diatur)' : ` sebesar ${rupiah(inv.jumlah)}`}.`,
      )
      await muat()
    } catch (e) {
      tampilGalat(e, 'Invoice gagal dibuat')
    } finally {
      setSibuk(false)
    }
  }

  async function simpanHarga(p: PaketInfo) {
    const teks = (harga[p.id] ?? '').trim()
    const nilai = teks === '' ? null : Number(teks.replace(/[^\d]/g, ''))
    if (nilai !== null && (!Number.isFinite(nilai) || nilai < 0)) {
      toast.error('Harga harus angka rupiah, atau kosongkan untuk "Hubungi admin".')
      return
    }
    setSibuk(true)
    try {
      await minta(`/api/platform/paket/${p.id}`, {
        method: 'PATCH',
        body: JSON.stringify({ harga_bulanan: nilai }),
      })
      toast.success(nilai === null ? `Harga ${p.nama} dikosongkan (Hubungi admin).` : `Harga ${p.nama} ${rupiah(nilai)}/bulan.`)
      await muat()
    } catch (e) {
      tampilGalat(e, 'Harga paket gagal disimpan')
    } finally {
      setSibuk(false)
    }
  }

  async function simpanPendaftaran() {
    setSibuk(true)
    try {
      const email = allowlist
        .split(/[\n,;]/)
        .map((e) => e.trim())
        .filter(Boolean)
      const d = await minta<SetelanPendaftaran>('/api/platform/pendaftaran', {
        method: 'PUT',
        body: JSON.stringify({ mode, email_diizinkan: email }),
      })
      setPendaftaran(d)
      toast.success(
        d.mode === 'terbuka'
          ? 'Pendaftaran publik dibuka.'
          : `Pendaftaran tertutup (undangan/allowlist ${d.email_diizinkan.length} email).`,
      )
      await muat()
    } catch (e) {
      tampilGalat(e, 'Pengaturan pendaftaran gagal disimpan')
    } finally {
      setSibuk(false)
    }
  }

  async function tangguhkanPengguna(u: PenggunaPlatform, tangguhkan: boolean) {
    setSibuk(true)
    try {
      await minta(`/api/platform/pengguna/${u.id}/tangguhkan`, {
        method: 'POST',
        body: JSON.stringify({ tangguhkan }),
      })
      toast.success(tangguhkan ? `${u.email} ditangguhkan.` : `${u.email} diaktifkan lagi.`)
      await muat()
    } catch (e) {
      tampilGalat(e, 'Status pengguna gagal diubah')
    } finally {
      setSibuk(false)
    }
  }

  async function izinkanBuatUsaha(u: PenggunaPlatform) {
    if (!pendaftaran) return
    const email = u.email.trim().toLowerCase()
    if (pendaftaran.email_diizinkan.some((e) => e.toLowerCase() === email)) return
    setSibuk(true)
    try {
      const d = await minta<SetelanPendaftaran>('/api/platform/pendaftaran', {
        method: 'PUT',
        body: JSON.stringify({
          mode: pendaftaran.mode,
          email_diizinkan: [...pendaftaran.email_diizinkan, email],
        }),
      })
      setPendaftaran(d)
      toast.success(`${u.email} diizinkan membuat usaha.`)
      await muat()
    } catch (e) {
      tampilGalat(e, 'Gagal mengizinkan pengguna membuat usaha')
    } finally {
      setSibuk(false)
    }
  }

  if (!memuat && !adalahPlatform) {
    return (
      <KeadaanKosong
        judul="Khusus superadmin platform"
        deskripsi="Halaman ini hanya untuk operator ULTIWA. Akun tenant tidak dapat mengaksesnya."
      />
    )
  }

  const tersaring = tenant.filter(
    (t) =>
      !cari.trim() ||
      t.nama.toLowerCase().includes(cari.trim().toLowerCase()) ||
      t.owner.some((o) => o.toLowerCase().includes(cari.trim().toLowerCase())),
  )

  const sudahDiizinkan = (u: PenggunaPlatform) =>
    pendaftaran?.mode === 'terbuka' ||
    Boolean(pendaftaran?.email_diizinkan.some((e) => e.toLowerCase() === u.email.toLowerCase()))
  const menunggu = (u: PenggunaPlatform) => !u.superadmin_platform && u.usaha.length === 0 && !sudahDiizinkan(u)

  const penggunaTersaring = penggunaTerdaftar.filter((u) => {
    if (saringan === 'menunggu' && !menunggu(u)) return false
    if (saringan === 'belum' && u.usaha.length > 0) return false
    if (saringan === 'superadmin' && !u.superadmin_platform) return false
    if (saringan === 'ditangguhkan' && u.status !== 'ditangguhkan') return false
    return (
      !cariPengguna.trim() ||
      u.nama.toLowerCase().includes(cariPengguna.trim().toLowerCase()) ||
      u.email.toLowerCase().includes(cariPengguna.trim().toLowerCase())
    )
  })

  const r = ringkasan
  const saringanPilihan: [SaringanPengguna, string][] = [
    ['semua', 'Semua'],
    ['menunggu', 'Menunggu persetujuan'],
    ['belum', 'Belum punya usaha'],
    ['superadmin', 'Superadmin'],
    ['ditangguhkan', 'Ditangguhkan'],
  ]

  return (
    <div className="space-y-4">
      <KepalaHalaman
        judul="Dashboard Platform"
        deskripsi="Satu layar operator SaaS: pengguna, tenant, keuangan manual, operasional, dan audit."
        remah={[{ label: 'Platform' }, { label: 'Dashboard Platform' }]}
      />

      <GalatBagian pesan={galat.ringkasan} />
      {r ? (
        <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
          <Kpi
            label="Pengguna terdaftar"
            nilai={String(r.pengguna.total)}
            catatan={`${r.pengguna.baru_7_hari} baru 7 hari · ${r.pengguna.superadmin} superadmin`}
          />
          <Kpi
            label="Menunggu persetujuan"
            nilai={String(r.pengguna.menunggu_persetujuan)}
            catatan={`${r.pengguna.belum_punya_usaha} belum punya usaha`}
          />
          <Kpi
            label="Tenant"
            nilai={String(r.tenant.total)}
            catatan={`${r.tenant.trial_aktif} trial · ${r.tenant.aktif} aktif · ${r.tenant.tunggakan} tunggakan · ${r.tenant.ditangguhkan} ditangguhkan`}
          />
          <Kpi
            label="Jatuh tempo 30 hari"
            nilai={String(r.tenant.jatuh_tempo_30_hari)}
            catatan={`${r.tenant.mode_terbatas} tenant mode terbatas`}
          />
          <Kpi
            label="MRR diketahui"
            nilai={rupiah(r.keuangan.mrr_diketahui)}
            catatan={
              r.keuangan.tenant_aktif_tanpa_harga > 0
                ? `${r.keuangan.tenant_aktif_tanpa_harga} tenant aktif belum ada harganya`
                : 'dari harga paket tenant aktif'
            }
          />
          <Kpi
            label="Invoice belum dibayar"
            nilai={String(r.keuangan.invoice_terbit)}
            catatan={`${rupiah(r.keuangan.invoice_terbit_jumlah)} tercatat${r.keuangan.invoice_terbit_tanpa_jumlah > 0 ? ` · ${r.keuangan.invoice_terbit_tanpa_jumlah} tanpa jumlah` : ''} · lunas total ${rupiah(r.keuangan.invoice_lunas_total)}`}
          />
          <Kpi
            label="Nomor WhatsApp terhubung"
            nilai={`${r.operasional.nomor_terhubung}/${r.operasional.nomor_total}`}
            catatan={`${r.operasional.nomor_aktif} aktif menerima chat · ${r.tenant.wa_terverifikasi} tenant WA terverifikasi`}
          />
          <Kpi
            label={`Pemakaian ${r.periode}`}
            nilai={`${r.operasional.pesan_masuk_bulan_ini + r.operasional.pesan_keluar_bulan_ini} pesan`}
            catatan={`${r.operasional.pesan_masuk_bulan_ini} masuk · ${r.operasional.pesan_keluar_bulan_ini} keluar · ${r.operasional.panggilan_ai_bulan_ini} AI · ${r.operasional.tiket_terbuka} tiket terbuka`}
          />
          <Kpi
            label="Pendaftaran"
            nilai={r.sistem.mode_pendaftaran === 'terbuka' ? 'Terbuka' : 'Tertutup'}
            catatan={`allowlist ${r.sistem.allowlist} email · ${r.keuangan.paket_tanpa_harga} paket belum ada harga`}
          />
        </div>
      ) : null}

      <Kartu>
        <KepalaKartu>
          <div>
            <JudulKartu>Pengguna terdaftar ({penggunaTerdaftar.length})</JudulKartu>
            <DeskripsiKartu>
              Semua akun yang sudah register, termasuk yang belum punya usaha dan menunggu izin membuat usaha.
            </DeskripsiKartu>
          </div>
          <Masukan
            placeholder="Cari nama / email pengguna…"
            value={cariPengguna}
            onChange={(e) => setCariPengguna(e.target.value)}
          />
        </KepalaKartu>
        <IsiKartu className="space-y-3">
          <GalatBagian pesan={galat.pengguna} />
          <div className="flex flex-wrap gap-2">
            {saringanPilihan.map(([nilai, label]) => (
              <Tombol
                key={nilai}
                type="button"
                ukuran="sm"
                varian={saringan === nilai ? 'utama' : 'garis'}
                onClick={() => setSaringan(nilai)}
              >
                {label}
              </Tombol>
            ))}
          </div>
          {penggunaTersaring.length === 0 ? (
            <KeadaanKosong judul="Tidak ada pengguna" deskripsi="Tidak ada pengguna yang cocok dengan saringan ini." />
          ) : (
            <ul className="divide-y">
              {penggunaTersaring.map((u) => (
                <li key={u.id} className="space-y-2 py-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <p className="text-sm font-semibold">
                        {u.nama} <span className="font-normal text-muted-foreground">({u.email})</span>
                      </p>
                      <p className="text-xs text-muted-foreground">
                        Terdaftar {formatWaktu(u.terdaftar_pada)} · Status {u.status}
                        {u.superadmin_platform ? ' · superadmin platform' : ''}
                        {' · '}
                        {u.usaha.length === 0
                          ? 'belum punya usaha'
                          : u.usaha.map((x) => `${x.nama ?? `usaha ${x.usaha_id}`} (${x.peran})`).join(', ')}
                      </p>
                    </div>
                    {menunggu(u) ? (
                      <span className="rounded-full bg-amber-100 px-2 py-0.5 text-xs font-medium text-amber-800">
                        menunggu persetujuan
                      </span>
                    ) : u.usaha.length === 0 && !u.superadmin_platform ? (
                      <span className="rounded-full bg-emerald-100 px-2 py-0.5 text-xs font-medium text-emerald-800">
                        sudah diizinkan, belum buat usaha
                      </span>
                    ) : null}
                  </div>
                  <div className="flex flex-wrap items-center gap-2">
                    {u.usaha.length === 0 && !u.superadmin_platform ? (
                      <Tombol
                        type="button"
                        ukuran="sm"
                        disabled={sibuk || sudahDiizinkan(u)}
                        onClick={() => void izinkanBuatUsaha(u)}
                      >
                        {sudahDiizinkan(u) ? 'Sudah diizinkan buat usaha' : 'Izinkan buat usaha'}
                      </Tombol>
                    ) : null}
                    {!u.superadmin_platform ? (
                      u.status === 'ditangguhkan' ? (
                        <Tombol
                          type="button"
                          varian="garis"
                          ukuran="sm"
                          disabled={sibuk}
                          onClick={() => void tangguhkanPengguna(u, false)}
                        >
                          Aktifkan lagi
                        </Tombol>
                      ) : (
                        <Tombol
                          type="button"
                          varian="bahaya"
                          ukuran="sm"
                          disabled={sibuk}
                          onClick={() => void tangguhkanPengguna(u, true)}
                        >
                          Tangguhkan
                        </Tombol>
                      )
                    ) : null}
                  </div>
                </li>
              ))}
            </ul>
          )}
        </IsiKartu>
      </Kartu>

      <Kartu>
        <KepalaKartu>
          <div>
            <JudulKartu className="flex items-center gap-2">
              <ShieldCheck className="size-4" /> Tenant ({tenant.length})
            </JudulKartu>
            <DeskripsiKartu>Pembayaran manual: perpanjang masa aktif setelah pembayaran diterima di luar sistem.</DeskripsiKartu>
          </div>
          <Masukan placeholder="Cari tenant / email owner…" value={cari} onChange={(e) => setCari(e.target.value)} />
        </KepalaKartu>
        <IsiKartu>
          <GalatBagian pesan={galat.tenant} />
          {tersaring.length === 0 ? (
            <KeadaanKosong judul="Tidak ada tenant" deskripsi="Tenant yang terdaftar akan tampil di sini." />
          ) : (
            <ul className="divide-y">
              {tersaring.map((t) => (
                <li key={t.usaha_id} className="space-y-2 py-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <p className="text-sm font-semibold">
                        {t.nama} <span className="font-normal text-muted-foreground">({t.slug})</span>
                      </p>
                      <p className="text-xs text-muted-foreground">
                        Owner: {t.owner.join(', ') || '—'} · Paket {t.paket?.nama ?? '—'}
                        {t.paket?.harga_bulanan != null ? ` ${rupiah(t.paket.harga_bulanan)}/bln` : ' (harga belum diatur)'} ·
                        Trial s.d. {formatTanggal(t.trial_berakhir_pada)} · Langganan s.d.{' '}
                        {formatTanggal(t.langganan_berakhir_pada)}
                        {t.mode_terbatas ? ' · mode terbatas' : ''}
                        {t.wa_terverifikasi ? ' · WA terverifikasi' : ''}
                      </p>
                      <p className="text-xs text-muted-foreground">
                        Pemakaian {t.periode}: nomor {t.pemakaian.nomor}/{t.paket?.limit_nomor ?? '—'} (
                        {t.nomor_terhubung ?? 0} terhubung, {t.nomor_aktif ?? 0} aktif) · anggota {t.pemakaian.anggota}/
                        {t.paket?.limit_anggota ?? '—'} · dokumen {t.pemakaian.dokumen}/{t.paket?.limit_dokumen ?? '—'} ·
                        grup {t.pemakaian.grup}/{t.paket?.limit_grup ?? '—'} · AI {t.pemakaian.panggilan_ai}/
                        {t.paket?.limit_ai_per_bulan ?? '—'} · pesan {t.pemakaian.pesan_masuk} masuk /{' '}
                        {t.pemakaian.pesan_keluar} keluar
                      </p>
                    </div>
                    <LencanaStatusTenant status={t.status_tenant} />
                  </div>
                  <div className="flex flex-wrap items-center gap-2">
                    <select
                      aria-label={`Paket ${t.nama}`}
                      className="rounded-md border bg-background px-2 py-1.5 text-sm"
                      value={t.paket?.id ?? ''}
                      disabled={sibuk}
                      onChange={(e) =>
                        void ubahTenant(t, { paket_id: Number(e.target.value) }, `Paket ${t.nama} diganti.`)
                      }
                    >
                      {paket.map((p) => (
                        <option key={p.id} value={p.id}>
                          {p.nama}
                        </option>
                      ))}
                    </select>
                    <select
                      aria-label={`Status ${t.nama}`}
                      className="rounded-md border bg-background px-2 py-1.5 text-sm"
                      value={t.status_tenant}
                      disabled={sibuk}
                      onChange={(e) =>
                        void ubahTenant(t, { status_tenant: e.target.value }, `Status ${t.nama} menjadi ${e.target.value}.`)
                      }
                    >
                      {STATUS.map((s) => (
                        <option key={s} value={s}>
                          {s}
                        </option>
                      ))}
                    </select>
                    <Tombol
                      type="button"
                      ukuran="sm"
                      disabled={sibuk}
                      onClick={() =>
                        void ubahTenant(t, { perpanjang_langganan_hari: 30 }, `${t.nama} diperpanjang 30 hari.`)
                      }
                    >
                      +30 hari
                    </Tombol>
                    <Tombol
                      type="button"
                      varian="garis"
                      ukuran="sm"
                      disabled={sibuk}
                      onClick={() =>
                        void ubahTenant(t, { perpanjang_langganan_hari: 365 }, `${t.nama} diperpanjang 365 hari.`)
                      }
                    >
                      +365 hari
                    </Tombol>
                    <Tombol
                      type="button"
                      varian="halus"
                      ukuran="sm"
                      disabled={sibuk}
                      onClick={() =>
                        void ubahTenant(t, { perpanjang_trial_hari: 14 }, `Trial ${t.nama} diperpanjang 14 hari.`)
                      }
                    >
                      Trial +14 hari
                    </Tombol>
                    <Tombol type="button" varian="garis" ukuran="sm" disabled={sibuk} onClick={() => void buatInvoice(t)}>
                      Buat invoice 30 hari
                    </Tombol>
                  </div>
                </li>
              ))}
            </ul>
          )}
        </IsiKartu>
      </Kartu>

      <div className="grid gap-4 lg:grid-cols-2">
        <Kartu>
          <KepalaKartu>
            <div>
              <JudulKartu>Jatuh tempo 30 hari</JudulKartu>
              <DeskripsiKartu>Daftar kerja penagihan/perpanjangan manual.</DeskripsiKartu>
            </div>
          </KepalaKartu>
          <IsiKartu>
            <GalatBagian pesan={galat.jatuhTempo} />
            {jatuhTempo.length === 0 ? (
              <p className="text-sm text-muted-foreground">Tidak ada tenant jatuh tempo dalam 30 hari.</p>
            ) : (
              <ul className="divide-y text-sm">
                {jatuhTempo.map((t) => (
                  <li key={t.usaha_id} className="flex flex-wrap justify-between gap-2 py-2">
                    <span>
                      <strong>{t.nama}</strong> · {t.owner.join(', ') || '—'}
                    </span>
                    <span className="text-muted-foreground">
                      {formatTanggal(t.berakhir_pada)} ({t.sisa_hari} hari)
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </IsiKartu>
        </Kartu>

        <Kartu>
          <KepalaKartu>
            <div>
              <JudulKartu>Pendaftaran</JudulKartu>
              <DeskripsiKartu>
                Mode saat ini: <strong>{pendaftaran?.mode ?? '—'}</strong>. Default beta tertutup; allowlist berisi
                email yang boleh membuat usaha.
              </DeskripsiKartu>
            </div>
          </KepalaKartu>
          <IsiKartu className="space-y-3">
            <GalatBagian pesan={galat.pendaftaran} />
            <select
              aria-label="Mode pendaftaran"
              className="rounded-md border bg-background px-3 py-2"
              value={mode}
              onChange={(e) => setMode(e.target.value as 'undangan' | 'terbuka')}
            >
              <option value="undangan">Tertutup (undangan/allowlist)</option>
              <option value="terbuka">Terbuka (publik)</option>
            </select>
            <AreaTeks
              aria-label="Allowlist email"
              placeholder={'satu email per baris\nbeta@contoh.id'}
              value={allowlist}
              onChange={(e) => setAllowlist(e.target.value)}
              rows={5}
            />
            <Tombol type="button" disabled={sibuk} onClick={() => void simpanPendaftaran()}>
              Simpan pendaftaran
            </Tombol>
          </IsiKartu>
        </Kartu>
      </div>

      <Kartu>
        <KepalaKartu>
          <div>
            <JudulKartu>Paket &amp; harga</JudulKartu>
            <DeskripsiKartu>
              Harga bulanan per paket. Kosong = tampil &quot;Hubungi admin&quot; di halaman harga dan invoice tanpa jumlah.
            </DeskripsiKartu>
          </div>
        </KepalaKartu>
        <IsiKartu>
          <GalatBagian pesan={galat.paket} />
          <ul className="divide-y text-sm">
            {paket.map((p) => (
              <li key={p.id} className="flex flex-wrap items-center justify-between gap-2 py-2">
                <span>
                  <strong>{p.nama}</strong> · {p.limit_nomor} nomor · {p.limit_anggota} anggota · AI{' '}
                  {p.limit_ai_per_bulan}/bln · {p.limit_dokumen} dokumen · {p.limit_grup} grup
                </span>
                <span className="flex items-center gap-2">
                  <Masukan
                    aria-label={`Harga ${p.nama}`}
                    placeholder="Hubungi admin"
                    inputMode="numeric"
                    value={harga[p.id] ?? ''}
                    onChange={(e) => setHarga((h) => ({ ...h, [p.id]: e.target.value }))}
                  />
                  <Tombol type="button" varian="garis" ukuran="sm" disabled={sibuk} onClick={() => void simpanHarga(p)}>
                    Simpan harga
                  </Tombol>
                </span>
              </li>
            ))}
          </ul>
        </IsiKartu>
      </Kartu>

      <PlatformAudit />

      <Kartu>
        <KepalaKartu>
          <div>
            <JudulKartu>Audit platform</JudulKartu>
            <DeskripsiKartu>Aksi operator dan tenant terakhir.</DeskripsiKartu>
          </div>
        </KepalaKartu>
        <IsiKartu>
          <GalatBagian pesan={galat.audit} />
          {audit.length === 0 ? (
            <p className="text-sm text-muted-foreground">Belum ada catatan audit.</p>
          ) : (
            <ul className="divide-y text-sm">
              {audit.slice(0, 50).map((a) => (
                <li key={a.id} className="flex flex-wrap justify-between gap-2 py-2">
                  <span>
                    <strong>{a.aksi}</strong> · {a.aktor_email ?? '—'}
                    {a.usaha_id ? ` · usaha ${a.usaha_id}` : ''}
                  </span>
                  <span className="text-muted-foreground">{formatWaktu(a.waktu)}</span>
                </li>
              ))}
            </ul>
          )}
        </IsiKartu>
      </Kartu>
    </div>
  )
}
