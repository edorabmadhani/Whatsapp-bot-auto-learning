import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Nomor } from '@/lib/ultiwa-api'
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

// ---------- Tiga aksi unofficial: Putuskan / Sambungkan ulang / Hapus ----------

function nomorUnofficial(status: string, extra: Partial<Nomor> = {}): Nomor {
  return {
    id: 3,
    nomor: '6285110504778',
    jalur: 'unofficial',
    usaha_id: null,
    usaha_nama: null,
    koneksi_kirim_id: null,
    label: null,
    dipakai_sistem_lama: false,
    auto_reply: false,
    aktif: false,
    status,
    punya_percakapan: false,
    ...extra,
  }
}

function pasangMintaUnofficial(items: Nomor[]) {
  mintaMock.mockImplementation(async (url: string, opsi?: { method?: string }) => {
    if (url === '/api/pengaturan') return SETELAN
    if (url.startsWith('/api/nomor?')) {
      return { items, total: items.length, halaman: 1, per_halaman: 100 }
    }
    if (url.startsWith('/api/usaha?')) {
      return { items: [], total: 0, halaman: 1, per_halaman: 100 }
    }
    if (url === '/api/nomor/unofficial' && opsi?.method === 'POST') {
      return { nomor: '6285110504778', status: 'qr', qr: 'QR-BARU', pairing_code: null, status_pada: null }
    }
    if (opsi?.method === 'POST' || opsi?.method === 'DELETE' || opsi?.method === 'PATCH') return {}
    throw new Error(`minta tak terduga: ${url} ${opsi?.method ?? 'GET'}`)
  })
}

async function renderHalamanUnofficial() {
  await act(async () => {
    render(<Halaman />)
  })
  await screen.findByText('6285110504778', undefined, { timeout: 15000 })
}

function panggilanKe(url: string, method: string) {
  return mintaMock.mock.calls.filter(
    (c) => c[0] === url && (c[1] as { method?: string } | undefined)?.method === method,
  )
}

describe('Nomor unofficial — tiga aksi terpisah sadar-status', () => {
  it('connected: tampil Putuskan + Hapus, TANPA Sambungkan ulang dan TANPA tombol gabungan lama', async () => {
    pasangMintaUnofficial([nomorUnofficial('connected')])
    await renderHalamanUnofficial()

    expect(screen.getByRole('button', { name: 'Putuskan' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Hapus' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Sambungkan ulang' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Putuskan \/ hapus/ })).not.toBeInTheDocument()
  })

  it('terputus: tampil Sambungkan ulang + Hapus, TANPA Putuskan', async () => {
    pasangMintaUnofficial([nomorUnofficial('terputus')])
    await renderHalamanUnofficial()

    expect(screen.getByRole('button', { name: 'Sambungkan ulang' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Hapus' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Putuskan' })).not.toBeInTheDocument()
  })

  it('needs-manual: tampil Sambungkan ulang + Hapus, TANPA Putuskan', async () => {
    pasangMintaUnofficial([nomorUnofficial('needs-manual')])
    await renderHalamanUnofficial()

    expect(screen.getByRole('button', { name: 'Sambungkan ulang' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Hapus' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Putuskan' })).not.toBeInTheDocument()
  })

  it('Putuskan: dialog menegaskan kredensial TETAP tersimpan, lalu POST /putus terkirim', async () => {
    pasangMintaUnofficial([nomorUnofficial('connected')])
    await renderHalamanUnofficial()

    fireEvent.click(screen.getByRole('button', { name: 'Putuskan' }))
    const dialog = await screen.findByRole('alertdialog', undefined, { timeout: 15000 })
    expect(within(dialog).getByText(/kredensial TETAP tersimpan/)).toBeInTheDocument()
    fireEvent.click(within(dialog).getByRole('button', { name: 'Putuskan' }))

    await waitFor(() => {
      expect(panggilanKe('/api/nomor/unofficial/6285110504778/putus', 'POST')).toHaveLength(1)
    })
    expect(panggilanKe('/api/nomor/unofficial/6285110504778', 'DELETE')).toHaveLength(0)
  })

  it('Hapus nomor BERriwayat: dialog bilang ditandai terputus + riwayat dipertahankan, lalu DELETE terkirim', async () => {
    pasangMintaUnofficial([nomorUnofficial('connected', { punya_percakapan: true })])
    await renderHalamanUnofficial()

    fireEvent.click(screen.getByRole('button', { name: 'Hapus' }))
    const dialog = await screen.findByRole('alertdialog', undefined, { timeout: 15000 })
    expect(within(dialog).getByText(/DIHAPUS PERMANEN/)).toBeInTheDocument()
    expect(within(dialog).getByText(/ditandai terputus dan riwayatnya dipertahankan/)).toBeInTheDocument()
    fireEvent.click(within(dialog).getByRole('button', { name: 'Hapus' }))

    await waitFor(() => {
      expect(panggilanKe('/api/nomor/unofficial/6285110504778', 'DELETE')).toHaveLength(1)
    })
  })

  it('Hapus nomor TANPA riwayat: dialog bilang baris hilang dari panel, lalu DELETE terkirim', async () => {
    pasangMintaUnofficial([nomorUnofficial('terputus', { punya_percakapan: false })])
    await renderHalamanUnofficial()

    fireEvent.click(screen.getByRole('button', { name: 'Hapus' }))
    const dialog = await screen.findByRole('alertdialog', undefined, { timeout: 15000 })
    expect(within(dialog).getByText(/baris nomor ini hilang dari panel/)).toBeInTheDocument()
    expect(within(dialog).queryByText(/riwayatnya dipertahankan/)).not.toBeInTheDocument()
    fireEvent.click(within(dialog).getByRole('button', { name: 'Hapus' }))

    await waitFor(() => {
      expect(panggilanKe('/api/nomor/unofficial/6285110504778', 'DELETE')).toHaveLength(1)
    })
  })

  it('Sambungkan ulang: POST /api/nomor/unofficial terkirim dengan nomor baris ini', async () => {
    pasangMintaUnofficial([nomorUnofficial('needs-manual')])
    await renderHalamanUnofficial()

    fireEvent.click(screen.getByRole('button', { name: 'Sambungkan ulang' }))

    await waitFor(() => {
      const p = panggilanKe('/api/nomor/unofficial', 'POST')
      expect(p).toHaveLength(1)
      const [, opsiSambung] = p[0] as unknown as [string, { body: string }]
      expect(JSON.parse(opsiSambung.body)).toEqual({ nomor: '6285110504778' })
    })
  })
})
