import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { Route } from './nomor'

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
  mode_usaha: 'tunggal',
  nomor_pemilik: null,
  autoreply_kata_handoff: [],
  autoreply_jeda_detik: 20,
}

// Nomor official yang terhubung tapi (bawaan) belum aktif.
let nomorAktif = false

function pasangMinta() {
  mintaMock.mockImplementation(async (url: string, opsi?: { method?: string; body?: string }) => {
    if (url === '/api/pengaturan') return SETELAN
    if (url.startsWith('/api/nomor?')) {
      return {
        items: [
          {
            id: 1,
            nomor: '6281234567890',
            jalur: 'official',
            usaha_id: null,
            usaha_nama: null,
            koneksi_kirim_id: 1,
            label: null,
            dipakai_sistem_lama: false,
            auto_reply: false,
            aktif: nomorAktif,
            status: 'terhubung',
          },
        ],
        total: 1,
        halaman: 1,
        per_halaman: 100,
      }
    }
    if (url.startsWith('/api/usaha?')) {
      return { items: [], total: 0, halaman: 1, per_halaman: 100 }
    }
    if (url === '/api/nomor/1' && opsi?.method === 'PATCH') {
      const isi = JSON.parse(opsi.body ?? '{}') as { aktif?: boolean }
      if (typeof isi.aktif === 'boolean') nomorAktif = isi.aktif
      return {}
    }
    throw new Error(`minta tak terduga: ${url}`)
  })
}

function panggilanPatch() {
  return mintaMock.mock.calls.filter(
    (c) => (c[1] as { method?: string } | undefined)?.method === 'PATCH',
  )
}

function sakelarAktif(): HTMLElement {
  const label = screen.getByText('Aktif menerima chat')
  const tombol = label.closest('label')?.querySelector('button')
  if (!tombol) throw new Error('sakelar aktif tidak ditemukan')
  return tombol
}

async function renderHalaman() {
  await act(async () => {
    render(<Halaman />)
  })
  await screen.findByText('Aktif menerima chat', undefined, { timeout: 15000 })
}

beforeEach(() => {
  mintaMock.mockReset()
  nomorAktif = false
})

describe('Nomor — sakelar aktif menerima chat', () => {
  it('nomor terhubung tapi nonaktif: sakelar mati + catatan tampil', async () => {
    pasangMinta()
    await renderHalaman()

    expect(screen.getByText('terhubung')).toBeInTheDocument()
    expect(sakelarAktif()).toHaveAttribute('data-state', 'unchecked')
    expect(
      screen.getByText(/Nonaktif — chat masuk dicatat tapi tidak dibalas otomatis/),
    ).toBeInTheDocument()
  })

  it('menyalakan sakelar mengirim PATCH {aktif:true} dan catatan hilang', async () => {
    pasangMinta()
    await renderHalaman()

    fireEvent.click(sakelarAktif())

    await waitFor(() => expect(panggilanPatch()).toHaveLength(1))
    const [url, opsi] = panggilanPatch()[0] as [string, { body: string }]
    expect(url).toBe('/api/nomor/1')
    expect(JSON.parse(opsi.body)).toEqual({ aktif: true })

    await waitFor(() =>
      expect(
        screen.queryByText(/Nonaktif — chat masuk dicatat tapi tidak dibalas otomatis/),
      ).not.toBeInTheDocument(),
    )
    expect(sakelarAktif()).toHaveAttribute('data-state', 'checked')
  })
})
