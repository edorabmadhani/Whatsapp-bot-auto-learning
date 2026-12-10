import { act, render, screen } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { Route } from './paket'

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
  useAuth: () => ({
    pengguna: {
      membership: [{ usaha_id: 1, nama_usaha: 'Cuci Mobil', peran: 'owner', status_tenant: 'aktif' }],
    },
  }),
}))

vi.mock('sonner', () => ({ toast: { success: vi.fn(), error: vi.fn() } }))

const Halaman = (Route as unknown as { options: { component: React.ComponentType } }).options.component

describe('Halaman Paket & Pemakaian', () => {
  beforeEach(() => {
    mintaMock.mockReset()
    mintaMock.mockImplementation(async (url: string) => {
      if (url === '/api/usaha/1/pemakaian') {
        return {
          usaha_id: 1,
          status_tenant: 'aktif',
          mode_terbatas: false,
          alasan_terbatas: null,
          paket: { id: 2, nama: 'Pro', limit_nomor: 10, limit_anggota: 10, limit_ai_per_bulan: 1000, limit_dokumen: 50, limit_grup: 20 },
          periode: '2026-12',
          pemakaian: { pesan_masuk: 5, pesan_keluar: 4, panggilan_ai: 25, token_ai: 100, nomor: 2, anggota: 3, dokumen: 4, grup: 1 },
          sisa_ai: 975,
          trial_berakhir_pada: null,
          langganan_berakhir_pada: 1798761600,
        }
      }
      if (url === '/api/usaha/1/audit') return { items: [] }
      throw new Error(`minta tak terduga: ${url}`)
    })
  })

  it('menampilkan paket, kuota, dan sisa AI', async () => {
    await act(async () => {
      render(<Halaman />)
    })
    expect(await screen.findByText(/Paket Pro/, {}, { timeout: 10000 })).toBeTruthy()
    expect(screen.getByText(/975/)).toBeTruthy()
    expect(screen.getByText(/Ekspor data/)).toBeTruthy()
  })
})
