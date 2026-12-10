import { act, fireEvent, render, screen } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { Route } from './platform'

const mintaMock = vi.fn()

vi.mock('@/components/layout/kepala-halaman', async () => {
  const React = await import('react')
  return {
    KepalaHalaman: ({ judul, aksi }: { judul: string; aksi?: React.ReactNode }) =>
      React.createElement('div', null, React.createElement('h1', null, judul), aksi),
  }
})

vi.mock('@/lib/ultiwa-api', () => ({
  minta: (...args: unknown[]) => mintaMock(...args),
  formatWaktu: () => '9 Des 19.00',
}))

vi.mock('@/lib/auth', () => ({
  useAuth: () => ({ pengguna: { superadmin_platform: true, membership: [] }, memuat: false }),
}))

vi.mock('sonner', () => ({ toast: { success: vi.fn(), error: vi.fn() } }))

const Halaman = (Route as unknown as { options: { component: React.ComponentType } }).options.component

const TENANT = {
  usaha_id: 1,
  nama: 'Utama',
  slug: 'utama',
  aktif: true,
  owner: ['pemilik@contoh.id'],
  status_tenant: 'aktif',
  mode_terbatas: false,
  alasan_terbatas: null,
  paket: { id: 2, nama: 'Pro', limit_nomor: 10, limit_anggota: 10, limit_ai_per_bulan: 1000, limit_dokumen: 50, limit_grup: 20 },
  periode: '2026-12',
  pemakaian: { pesan_masuk: 0, pesan_keluar: 0, panggilan_ai: 0, token_ai: 0, nomor: 1, anggota: 1, dokumen: 0, grup: 0 },
  sisa_ai: 1000,
  trial_berakhir_pada: null,
  langganan_berakhir_pada: 1798761600,
}

describe('Panel Platform', () => {
  beforeEach(() => {
    mintaMock.mockReset()
    mintaMock.mockImplementation(async (url: string, opsi?: { method?: string }) => {
      if (url.startsWith('/api/platform/tenant?')) return { items: [TENANT], total: 1, halaman: 1, per_halaman: 100 }
      if (url === '/api/platform/paket') return { items: [TENANT.paket] }
      if (url.startsWith('/api/platform/jatuh-tempo')) return { items: [] }
      if (url === '/api/platform/pendaftaran' && opsi?.method === 'PUT')
        return { mode: 'undangan', email_diizinkan: ['lama@contoh.id', 'baru@contoh.id'] }
      if (url === '/api/platform/pendaftaran') return { mode: 'undangan', email_diizinkan: ['lama@contoh.id'] }
      if (url.startsWith('/api/platform/pengguna?'))
        return {
          items: [
            {
              id: 7,
              nama: 'Baru Register',
              email: 'baru@contoh.id',
              status: 'aktif',
              superadmin_platform: false,
              usaha: [],
              terdaftar_pada: 1796807460,
            },
          ],
          total: 1,
          halaman: 1,
          per_halaman: 100,
        }
      if (url === '/api/platform/audit') return { items: [] }
      if (url === '/api/platform/ringkasan')
        return {
          waktu_server: 1796807460,
          periode: '2026-12',
          pengguna: { total: 3, superadmin: 1, belum_punya_usaha: 1, menunggu_persetujuan: 1, ditangguhkan: 0, baru_7_hari: 1 },
          tenant: { total: 1, trial_aktif: 0, aktif: 1, tunggakan: 0, ditangguhkan: 0, mode_terbatas: 0, jatuh_tempo_30_hari: 0, wa_terverifikasi: 0 },
          keuangan: { mrr_diketahui: 0, tenant_aktif_tanpa_harga: 1, paket_tanpa_harga: 3, invoice_terbit: 0, invoice_terbit_jumlah: 0, invoice_terbit_tanpa_jumlah: 0, invoice_lunas_total: 0, invoice_lunas_jumlah: 0 },
          operasional: { nomor_total: 0, nomor_terhubung: 0, nomor_aktif: 0, tiket_terbuka: 0, pesan_masuk_bulan_ini: 0, pesan_keluar_bulan_ini: 0, panggilan_ai_bulan_ini: 0 },
          sistem: { mode_pendaftaran: 'undangan', allowlist: 1 },
        }
      if (url === '/api/platform/funnel')
        return { terdaftar: 2, menunggu_persetujuan: 1, punya_usaha: 1, usaha_dibuat: 1, trial_aktif: 0, aktif_berbayar: 1, kedaluwarsa: 0, ditangguhkan: 0 }
      if (url === '/api/platform/invoice') return { items: [] }
      if (url === '/api/platform/tiket') return { items: [] }
      if (url === '/api/platform/tenant/1' && opsi?.method === 'PATCH') return TENANT
      throw new Error(`minta tak terduga: ${url}`)
    })
  })

  it('menampilkan tenant dan perpanjang manual memanggil PATCH', async () => {
    await act(async () => {
      render(<Halaman />)
    })
    expect(await screen.findByText(/Utama/, {}, { timeout: 10000 })).toBeTruthy()
    expect(screen.getByText(/Mode saat ini/)).toBeTruthy()
    await act(async () => {
      fireEvent.click(screen.getByText('+30 hari'))
    })
    const patch = mintaMock.mock.calls.find(
      (c) => c[0] === '/api/platform/tenant/1' && (c[1] as { method?: string })?.method === 'PATCH',
    )
    expect(patch).toBeTruthy()
    expect(JSON.parse((patch![1] as { body: string }).body)).toEqual({ perpanjang_langganan_hari: 30 })
  })

  it('KPI ringkasan tampil dan kegagalan satu bagian tidak mengosongkan daftar pengguna', async () => {
    const asli = mintaMock.getMockImplementation()
    mintaMock.mockImplementation(async (url: string, opsi?: { method?: string }) => {
      if (url === '/api/platform/tenant?per_halaman=100') throw new Error('tenant rusak')
      return asli!(url, opsi)
    })
    await act(async () => {
      render(<Halaman />)
    })
    expect(await screen.findByText(/baru@contoh\.id/, {}, { timeout: 10000 })).toBeTruthy()
    expect(screen.getAllByText(/Menunggu persetujuan/).length).toBeGreaterThan(0)
    expect(screen.getAllByText(/Pengguna terdaftar/).length).toBeGreaterThan(0)
    expect(screen.getByText(/Bagian ini gagal dimuat/)).toBeTruthy()
  })

  it('menampilkan pengguna belum punya usaha dan izinkan menambah allowlist tanpa menimpa', async () => {
    await act(async () => {
      render(<Halaman />)
    })
    expect(await screen.findByText(/baru@contoh\.id/, {}, { timeout: 10000 })).toBeTruthy()
    expect(screen.getAllByText(/belum punya usaha/).length).toBeGreaterThan(0)
    await act(async () => {
      fireEvent.click(screen.getByText('Izinkan buat usaha'))
    })
    const put = mintaMock.mock.calls.find(
      (c) => c[0] === '/api/platform/pendaftaran' && (c[1] as { method?: string })?.method === 'PUT',
    )
    expect(put).toBeTruthy()
    expect(JSON.parse((put![1] as { body: string }).body)).toEqual({
      mode: 'undangan',
      email_diizinkan: ['lama@contoh.id', 'baru@contoh.id'],
    })
  })
})
