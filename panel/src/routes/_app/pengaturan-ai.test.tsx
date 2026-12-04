import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { ProviderAi } from '@/lib/ultiwa-api'
import { Route } from './pengaturan-ai'

const mintaMock = vi.fn()

vi.mock('@/lib/ultiwa-api', () => ({
  minta: (...args: unknown[]) => mintaMock(...args),
  formatWaktu: (v: number | null) => (v ? String(v) : '—'),
}))

vi.mock('sonner', () => ({
  toast: { success: vi.fn(), error: vi.fn() },
}))

const Halaman = (
  Route as unknown as { options: { component: React.ComponentType } }
).options.component

function provider(aktif: boolean): ProviderAi {
  return {
    id: 7,
    nama: 'Claude Uji',
    metode_auth: 'oauth',
    jenis_preset: 'claude',
    base_url: null,
    api_key: null,
    oauth_access: '****5555',
    oauth_refresh: '****6666',
    oauth_kedaluwarsa_pada: null,
    akun_email: 'uji@contoh.id',
    akun_nama: 'Uji',
    terakhir_cek_pada: null,
    status_koneksi: 'terhubung',
    aktif,
    oauth_terkonfigurasi: true,
    preset_label: 'Claude',
    oauth_varian: 'manual',
    oauth_alasan_belum: null,
  }
}

function pasangMinta(aktif: boolean) {
  mintaMock.mockImplementation(async (url: string, opsi?: { method?: string }) => {
    if (url.startsWith('/api/provider-ai?')) return { items: [provider(aktif)] }
    if (url === '/api/fungsi-ai') return { items: [] }
    if (opsi?.method === 'PATCH' || opsi?.method === 'DELETE') return {}
    throw new Error(`minta tak terduga: ${url}`)
  })
}

/** Komponen route dibungkus lazy oleh router — render pertama perlu
 * flush act agar modulnya selesai dimuat. */
async function renderHalaman() {
  await act(async () => {
    render(<Halaman />)
  })
}

function panggilan(method: string) {
  return mintaMock.mock.calls.filter(
    (c) => (c[1] as { method?: string } | undefined)?.method === method,
  )
}

beforeEach(() => {
  mintaMock.mockReset()
})

describe('Pengaturan AI — Nonaktifkan ≠ Hapus', () => {
  it('Nonaktifkan membuka dialog nonaktif dan hanya mengirim PATCH aktif=false', async () => {
    pasangMinta(true)
    await renderHalaman()

    const pemicu = await screen.findByRole('button', { name: /Nonaktifkan/ }, { timeout: 8000 })
    fireEvent.click(pemicu)

    // Judul + isi dialog harus bicara NONAKTIF (token tersimpan), bukan hapus.
    expect(await screen.findByText('Nonaktifkan provider "Claude Uji"?', undefined, { timeout: 8000 })).toBeInTheDocument()
    expect(screen.getByText(/Token dan konfigurasi tetap tersimpan/)).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: 'Nonaktifkan' }))

    await waitFor(() => expect(panggilan('PATCH')).toHaveLength(1))
    const [url, opsi] = panggilan('PATCH')[0] as [string, { body: string }]
    expect(url).toBe('/api/provider-ai/7')
    expect(JSON.parse(opsi.body)).toEqual({ aktif: false })
    expect(panggilan('DELETE')).toHaveLength(0)
  })

  it('Hapus membuka dialog hapus permanen dan hanya mengirim DELETE', async () => {
    pasangMinta(true)
    await renderHalaman()

    const pemicu = await screen.findByRole('button', { name: /^Hapus$/ }, { timeout: 8000 })
    fireEvent.click(pemicu)

    expect(await screen.findByText('Hapus provider "Claude Uji" secara permanen?', undefined, { timeout: 8000 })).toBeInTheDocument()
    expect(screen.getByText(/DIHAPUS PERMANEN/)).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: 'Hapus' }))

    await waitFor(() => expect(panggilan('DELETE')).toHaveLength(1))
    expect(panggilan('DELETE')[0]?.[0]).toBe('/api/provider-ai/7')
    expect(panggilan('PATCH')).toHaveLength(0)
  })

  it('provider nonaktif menampilkan Aktifkan yang mengirim PATCH aktif=true', async () => {
    pasangMinta(false)
    await renderHalaman()

    const aktifkan = await screen.findByRole('button', { name: /Aktifkan/ }, { timeout: 8000 })
    expect(screen.queryByRole('button', { name: /Nonaktifkan/ })).not.toBeInTheDocument()
    fireEvent.click(aktifkan)

    await waitFor(() => expect(panggilan('PATCH')).toHaveLength(1))
    const [, opsi] = panggilan('PATCH')[0] as [string, { body: string }]
    expect(JSON.parse(opsi.body)).toEqual({ aktif: true })
    expect(panggilan('DELETE')).toHaveLength(0)
  })
})
