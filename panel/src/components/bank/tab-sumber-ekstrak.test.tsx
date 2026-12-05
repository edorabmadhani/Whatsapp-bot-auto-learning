import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { FaktaSumberData, UsulanSumberData } from '@/lib/ultiwa-api'
import { TabSumberEkstrak } from './tab-sumber-ekstrak'

const mintaMock = vi.fn()

vi.mock('@/lib/ultiwa-api', () => ({
  minta: (...args: unknown[]) => mintaMock(...args),
}))

vi.mock('sonner', () => ({
  toast: { success: vi.fn(), error: vi.fn() },
}))

vi.setConfig({ testTimeout: 30000 })

function usulan(patch: Partial<UsulanSumberData>): UsulanSumberData {
  return {
    id: 1,
    usaha_id: 1,
    dokumen_id: 7,
    nama_dokumen: 'Rundown Kopdar.pdf',
    potongan_id: 3,
    kunci: 'kuota_peserta',
    label: 'Kuota Peserta',
    nilai: '20 orang',
    kutipan_sumber: 'Kuota peserta kopdar adalah 20 orang.',
    kutipan_valid: true,
    fokus: null,
    status: 'menunggu',
    dibuat_pada: 1700000000,
    diputuskan_pada: null,
    ...patch,
  }
}

function fakta(patch: Partial<FaktaSumberData>): FaktaSumberData {
  return {
    id: 1,
    usaha_id: 1,
    sumber_data_id: 9,
    kunci: 'lokasi_kopdar',
    label: 'Lokasi Kopdar',
    nilai: 'Arrah Pulang Coffee',
    dokumen_id: 7,
    nama_dokumen: 'Rundown Kopdar.pdf',
    potongan_id: 3,
    kutipan_sumber: 'di Arrah Pulang Coffee, Berkoh.',
    perlu_ditinjau: false,
    aktif: true,
    dibuat_pada: 1700000000,
    ...patch,
  }
}

let daftarUsulan: UsulanSumberData[] = []
let daftarFakta: FaktaSumberData[] = []

function pasangMinta() {
  mintaMock.mockImplementation(async (url: string, opsi?: { method?: string }) => {
    if (url.startsWith('/api/usulan-sumber-data?')) {
      return { items: daftarUsulan, total: daftarUsulan.length, halaman: 1, per_halaman: 100 }
    }
    if (url.startsWith('/api/fakta-sumber-data?')) {
      return { items: daftarFakta, total: daftarFakta.length, halaman: 1, per_halaman: 100 }
    }
    if (url.includes('/setujui')) return {}
    if (url.includes('/tolak')) return {}
    if (opsi?.method === 'PATCH') return {}
    if (opsi?.method === 'DELETE') return undefined
    throw new Error(`minta tak terduga: ${url}`)
  })
}

function panggilan(method: string, potonganUrl: string) {
  return mintaMock.mock.calls.filter((c) => {
    const [url, opsi] = c as [string, { method?: string } | undefined]
    return opsi?.method === method && url.includes(potonganUrl)
  })
}

async function renderTab() {
  await act(async () => {
    render(<TabSumberEkstrak usahaId={1} />)
  })
  await screen.findByText('Usulan Ekstrak', undefined, { timeout: 15000 })
}

beforeEach(() => {
  mintaMock.mockReset()
  daftarUsulan = []
  daftarFakta = []
  pasangMinta()
})

describe('Tab Sumber Ekstrak', () => {
  it('menampilkan usulan dengan kutipan + lencana validasi, setujui tanpa konflik langsung POST', async () => {
    daftarUsulan = [usulan({}), usulan({ id: 2, kunci: 'hadiah_utama', kutipan_valid: false })]
    await renderTab()
    expect(await screen.findByText('{{kuota_peserta}}')).toBeTruthy()
    expect(screen.getByText('kutipan terverifikasi')).toBeTruthy()
    expect(screen.getByText(/kutipan tidak ditemukan di dokumen/)).toBeTruthy()
    expect(screen.getAllByText(/Kuota peserta kopdar adalah 20 orang/).length).toBeGreaterThan(0)

    const [tombolSetujui] = screen.getAllByRole('button', { name: /Setujui/ })
    if (!tombolSetujui) throw new Error('tombol Setujui tidak ditemukan')
    fireEvent.click(tombolSetujui)
    await waitFor(() => expect(panggilan('POST', '/setujui')).toHaveLength(1))
    const [, opsi] = panggilan('POST', '/setujui')[0] as [string, { body?: string }]
    expect(JSON.parse(opsi.body ?? '{}')).toEqual({})
  })

  it('konflik kunci membuka dialog: ganti nilai lama mengirim konflik=ganti', async () => {
    daftarUsulan = [usulan({})]
    daftarFakta = [fakta({ kunci: 'kuota_peserta', nilai: '15 orang' })]
    await renderTab()
    fireEvent.click(await screen.findByRole('button', { name: /Setujui/ }))
    expect(await screen.findByText(/sudah dipakai/)).toBeTruthy()
    expect(screen.getAllByText('15 orang').length).toBeGreaterThan(0)
    // Belum ada POST setujui sebelum pemilik memutuskan.
    expect(panggilan('POST', '/setujui')).toHaveLength(0)

    fireEvent.click(screen.getByRole('button', { name: 'Ganti nilai lama' }))
    await waitFor(() => expect(panggilan('POST', '/setujui')).toHaveLength(1))
    const [, opsi] = panggilan('POST', '/setujui')[0] as [string, { body?: string }]
    expect(JSON.parse(opsi.body ?? '{}')).toEqual({ konflik: 'ganti' })
  })

  it('fakta perlu ditinjau: lencana tampil dan tombol tandai mengirim PATCH perlu_ditinjau=false', async () => {
    daftarFakta = [fakta({ perlu_ditinjau: true })]
    await renderTab()
    expect(await screen.findByText('perlu ditinjau')).toBeTruthy()
    expect(screen.getByText(/dari dokumen: Rundown Kopdar\.pdf/)).toBeTruthy()
    fireEvent.click(screen.getByRole('button', { name: /Tandai sudah ditinjau/ }))
    await waitFor(() => expect(panggilan('PATCH', '/api/fakta-sumber-data/1')).toHaveLength(1))
    const [, opsi] = panggilan('PATCH', '/api/fakta-sumber-data/1')[0] as [string, { body?: string }]
    expect(JSON.parse(opsi.body ?? '{}')).toEqual({ perlu_ditinjau: false })
  })
})
