import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { TabSinonim } from './tab-sinonim'

const mintaMock = vi.fn()

vi.mock('@/lib/ultiwa-api', () => ({
  minta: (...args: unknown[]) => mintaMock(...args),
  formatWaktu: (v: number | null) => (v ? String(v) : '—'),
}))

vi.mock('sonner', () => ({
  toast: { success: vi.fn(), error: vi.fn() },
}))

vi.setConfig({ testTimeout: 30000 })

const GRUP_GLOBAL = {
  id: 1,
  usaha_id: null,
  label: 'harga-dasar',
  kata: ['harga', 'biaya'],
  varian_typo: [],
  sumber: 'dasar',
  aktif: true,
}
const GRUP_USAHA = {
  id: 2,
  usaha_id: 1,
  label: 'promo',
  kata: ['promo', 'diskon'],
  varian_typo: ['promoo'],
  sumber: 'usaha',
  aktif: true,
}
const USULAN = {
  id: 5,
  label: 'garansi',
  kata: ['garansi', 'jaminan'],
  sumber: 'ai',
  status: 'menunggu',
  dibuat_pada: 1700000000,
}

function daftarKosong() {
  return { items: [], total: 0, halaman: 1, per_halaman: 100 }
}

function pasangMinta() {
  mintaMock.mockImplementation(async (url: string, opsi?: { method?: string; body?: string }) => {
    if (url.startsWith('/api/sinonim/kata?')) return daftarKosong()
    if (url.startsWith('/api/sinonim/tak-terjawab?')) return daftarKosong()
    if (url.startsWith('/api/sinonim/usulan?')) {
      return { items: [USULAN], total: 1, halaman: 1, per_halaman: 100 }
    }
    if (url.startsWith('/api/sinonim?')) {
      return { items: [GRUP_GLOBAL, GRUP_USAHA], total: 2, halaman: 1, per_halaman: 100 }
    }
    if (url === '/api/sinonim/cari' && opsi?.method === 'POST') {
      return {
        kandidat: [
          { kata: 'harga', sumber: 'dasar' },
          { kata: 'tarif', sumber: 'dokumen' },
        ],
      }
    }
    if (url === '/api/sinonim/usulan/5/setujui' && opsi?.method === 'POST') return {}
    if (opsi?.method === 'POST' || opsi?.method === 'PATCH' || opsi?.method === 'DELETE') return {}
    throw new Error(`minta tak terduga: ${url}`)
  })
}

function panggilan(method: string, urlPersis?: string) {
  return mintaMock.mock.calls.filter((c) => {
    const [url, opsi] = c as [string, { method?: string } | undefined]
    return opsi?.method === method && (!urlPersis || url === urlPersis)
  })
}

async function renderTab() {
  await act(async () => {
    render(<TabSinonim usahaId={1} />)
  })
  await screen.findByText('harga-dasar', undefined, { timeout: 15000 })
}

beforeEach(() => {
  mintaMock.mockReset()
})

describe('Tab Sinonim', () => {
  it('grup global terkunci: lencana "Kamus dasar" tanpa Edit/sakelar/menu; grup usaha punya kendali penuh', async () => {
    pasangMinta()
    await renderTab()

    const barisGlobal = screen.getByText('harga-dasar').closest('li') as HTMLElement
    expect(within(barisGlobal).getByText('Kamus dasar')).toBeInTheDocument()
    expect(within(barisGlobal).queryByRole('button', { name: /Edit/ })).not.toBeInTheDocument()
    expect(within(barisGlobal).queryByRole('switch')).not.toBeInTheDocument()
    expect(within(barisGlobal).queryByRole('button', { name: /Aksi lain/ })).not.toBeInTheDocument()

    const barisUsaha = screen.getByText('promo').closest('li') as HTMLElement
    expect(within(barisUsaha).getByRole('button', { name: /Edit/ })).toBeInTheDocument()
    expect(within(barisUsaha).getByRole('switch')).toBeInTheDocument()
    expect(within(barisUsaha).queryByText('Kamus dasar')).not.toBeInTheDocument()
  })

  it('Cari Sinonim menampilkan kandidat beserta lencana sumbernya', async () => {
    pasangMinta()
    await renderTab()

    fireEvent.change(screen.getByLabelText('Kata yang dicari'), { target: { value: 'harga' } })
    fireEvent.click(screen.getByRole('button', { name: /^Cari$/ }))

    expect(await screen.findByText('tarif', undefined, { timeout: 15000 })).toBeInTheDocument()
    expect(screen.getByText('dokumen')).toBeInTheDocument()
    expect(screen.getByText('dasar')).toBeInTheDocument()

    await waitFor(() => expect(panggilan('POST', '/api/sinonim/cari')).toHaveLength(1))
    const [, opsi] = panggilan('POST', '/api/sinonim/cari')[0] as [string, { body: string }]
    expect(JSON.parse(opsi.body)).toEqual({ usaha_id: 1, kata: 'harga', pakai_ai: false })

    // Simpan sebagai grup mengirim kandidat terpilih (semua tercentang bawaan).
    fireEvent.click(screen.getByRole('button', { name: 'Simpan sebagai grup' }))
    await waitFor(() => expect(panggilan('POST', '/api/sinonim')).toHaveLength(1))
    const [, opsiSimpan] = panggilan('POST', '/api/sinonim')[0] as [string, { body: string }]
    expect(JSON.parse(opsiSimpan.body)).toEqual({
      usaha_id: 1,
      label: 'harga',
      kata: ['harga', 'tarif'],
    })
  })

  it('Setujui pada usulan AI mengirim POST ke endpoint setujui', async () => {
    pasangMinta()
    await renderTab()

    const barisUsulan = (await screen.findByText('garansi')).closest('li') as HTMLElement
    fireEvent.click(within(barisUsulan).getByRole('button', { name: 'Setujui' }))

    await waitFor(() =>
      expect(panggilan('POST', '/api/sinonim/usulan/5/setujui')).toHaveLength(1),
    )
  })
})
