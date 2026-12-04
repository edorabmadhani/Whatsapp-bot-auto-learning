import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { Route } from './usaha'

const mintaMock = vi.fn()

vi.mock('@/lib/ultiwa-api', () => ({
  minta: (...args: unknown[]) => mintaMock(...args),
}))

vi.mock('sonner', () => ({
  toast: { success: vi.fn(), error: vi.fn() },
}))

vi.setConfig({ testTimeout: 30000 })

const Halaman = (
  Route as unknown as { options: { component: React.ComponentType } }
).options.component

const SETELAN = {
  mode_jalur: 'campuran',
  mode_usaha: 'multi',
  nomor_pemilik: null,
  autoreply_kata_handoff: [],
  autoreply_jeda_detik: 20,
}

let namaTersimpan = 'Cuci Mobil'

function pasangMinta() {
  mintaMock.mockImplementation(async (url: string, opsi?: { method?: string; body?: string }) => {
    if (url === '/api/pengaturan') return SETELAN
    if (url.startsWith('/api/usaha?')) {
      return {
        items: [{ id: 1, nama: namaTersimpan, slug: 'cuci-mobil', aktif: true }],
        total: 1,
        halaman: 1,
        per_halaman: 100,
      }
    }
    if (url === '/api/usaha/1' && opsi?.method === 'PATCH') {
      const isi = JSON.parse(opsi.body ?? '{}') as { nama?: string; aktif?: boolean }
      if (isi.nama) namaTersimpan = isi.nama
      return {}
    }
    throw new Error(`minta tak terduga: ${url}`)
  })
}

function panggilan(method: string) {
  return mintaMock.mock.calls.filter(
    (c) => (c[1] as { method?: string } | undefined)?.method === method,
  )
}

async function renderHalaman() {
  await act(async () => {
    render(<Halaman />)
  })
  await screen.findByRole('button', { name: /^Edit$/ }, { timeout: 15000 })
}

beforeEach(() => {
  mintaMock.mockReset()
  namaTersimpan = 'Cuci Mobil'
})

describe('Usaha — pola Edit (bukan input + Simpan selalu tampil)', () => {
  it('baris tampil hanya-baca: nama + slug + tombol Edit, tanpa kolom nama & tanpa Simpan', async () => {
    pasangMinta()
    await renderHalaman()

    expect(screen.getByText('Cuci Mobil')).toBeInTheDocument()
    expect(screen.getByText('(cuci-mobil)')).toBeInTheDocument()
    expect(screen.queryByDisplayValue('Cuci Mobil')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Simpan/ })).not.toBeInTheDocument()
  })

  it('Edit → ubah nama → Simpan mengirim PATCH lalu kembali hanya-baca dengan nama baru', async () => {
    pasangMinta()
    await renderHalaman()

    fireEvent.click(screen.getByRole('button', { name: /^Edit$/ }))
    const kolom = await screen.findByDisplayValue('Cuci Mobil')
    fireEvent.change(kolom, { target: { value: 'Cuci Mobil Baru' } })
    fireEvent.click(screen.getByRole('button', { name: /Simpan/ }))

    await waitFor(() => expect(panggilan('PATCH')).toHaveLength(1))
    const [url, opsi] = panggilan('PATCH')[0] as [string, { body: string }]
    expect(url).toBe('/api/usaha/1')
    expect(JSON.parse(opsi.body)).toEqual({ nama: 'Cuci Mobil Baru' })

    // Setelah muat ulang, baris kembali hanya-baca dengan nama baru.
    expect(await screen.findByText('Cuci Mobil Baru')).toBeInTheDocument()
    expect(screen.queryByDisplayValue('Cuci Mobil Baru')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: /^Edit$/ })).toBeInTheDocument()
  })

  it('Batal membuang perubahan draf dan kembali hanya-baca tanpa PATCH', async () => {
    pasangMinta()
    await renderHalaman()

    fireEvent.click(screen.getByRole('button', { name: /^Edit$/ }))
    const kolom = await screen.findByDisplayValue('Cuci Mobil')
    fireEvent.change(kolom, { target: { value: 'Nama Sembarangan' } })
    fireEvent.click(screen.getByRole('button', { name: 'Batal' }))

    expect(screen.queryByDisplayValue('Nama Sembarangan')).not.toBeInTheDocument()
    expect(screen.getByText('Cuci Mobil')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /^Edit$/ })).toBeInTheDocument()
    expect(panggilan('PATCH')).toHaveLength(0)
  })
})
