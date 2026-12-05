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
let personaTersimpan: Record<string, unknown> | null = null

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
    if (url === '/api/persona/1' && (!opsi?.method || opsi.method === 'GET')) {
      return { persona: personaTersimpan }
    }
    if (url === '/api/persona/1' && opsi?.method === 'PUT') {
      const isi = JSON.parse(opsi.body ?? '{}') as Record<string, unknown>
      personaTersimpan = {
        id: 7,
        usaha_id: 1,
        nama: isi.nama,
        karakter: isi.karakter ?? '',
        gaya_bahasa: isi.gaya_bahasa ?? '',
        instruksi_wajib: isi.instruksi_wajib || null,
        larangan: isi.larangan || null,
      }
      return personaTersimpan
    }
    if (url === '/api/persona/1' && opsi?.method === 'DELETE') {
      personaTersimpan = null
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
  personaTersimpan = null
})

describe('Usaha — pola Edit (bukan input + Simpan selalu tampil)', () => {
  it('baris tampil hanya-baca: nama + slug + tombol Edit, tanpa kolom nama & tanpa Simpan', async () => {
    pasangMinta()
    await renderHalaman()

    // Nama usaha tampil di baris usaha DAN di kepala seksi Persona.
    expect(screen.getAllByText('Cuci Mobil').length).toBeGreaterThan(0)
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
    expect((await screen.findAllByText('Cuci Mobil Baru')).length).toBeGreaterThan(0)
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
    expect(screen.getAllByText('Cuci Mobil').length).toBeGreaterThan(0)
    expect(screen.getByRole('button', { name: /^Edit$/ })).toBeInTheDocument()
    expect(panggilan('PATCH')).toHaveLength(0)
  })
})

describe('Persona CS per usaha — pola Edit yang sama', () => {
  it('belum diatur: hanya-baca + tombol Atur persona, tanpa formulir', async () => {
    pasangMinta()
    await renderHalaman()

    expect(await screen.findByText('Persona CS')).toBeInTheDocument()
    expect(screen.getByText('belum diatur')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /Atur persona/ })).toBeInTheDocument()
    expect(screen.queryByLabelText(/Nama bot/)).not.toBeInTheDocument()
  })

  it('Atur persona → isi → Simpan mengirim PUT lalu tampil hanya-baca', async () => {
    pasangMinta()
    await renderHalaman()

    fireEvent.click(await screen.findByRole('button', { name: /Atur persona/ }))
    fireEvent.change(screen.getByLabelText(/Nama bot/), { target: { value: 'Sinta' } })
    fireEvent.change(screen.getByLabelText('Karakter'), {
      target: { value: 'Ceria dan hangat, selalu memperkenalkan diri.' },
    })
    fireEvent.change(screen.getByLabelText(/Gaya bahasa & sapaan/), {
      target: { value: "Sebut diri 'aku', panggil pelanggan 'Kak'." },
    })
    fireEvent.click(screen.getByRole('button', { name: /Simpan/ }))

    await waitFor(() => expect(panggilan('PUT')).toHaveLength(1))
    const [url, opsi] = panggilan('PUT')[0] as [string, { body: string }]
    expect(url).toBe('/api/persona/1')
    const isi = JSON.parse(opsi.body) as Record<string, string>
    expect(isi.nama).toBe('Sinta')
    expect(isi.karakter).toContain('Ceria dan hangat')

    // Setelah simpan + muat ulang: hanya-baca, nama bot tampil, formulir hilang.
    expect(await screen.findByText(/bot “Sinta”/)).toBeInTheDocument()
    expect(screen.getByText('Ceria dan hangat, selalu memperkenalkan diri.')).toBeInTheDocument()
    expect(screen.queryByLabelText(/Nama bot/)).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /Simpan/ })).not.toBeInTheDocument()
  })
})
