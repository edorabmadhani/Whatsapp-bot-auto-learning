import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Dokumen } from '@/lib/ultiwa-api'
import { TabDokumen } from './tab-dokumen'

const mintaMock = vi.fn()

vi.mock('@/lib/ultiwa-api', () => ({
  minta: (...args: unknown[]) => mintaMock(...args),
}))

vi.mock('sonner', () => ({
  toast: { success: vi.fn(), error: vi.fn() },
}))

vi.setConfig({ testTimeout: 30000 })

function dokumen(patch: Partial<Dokumen>): Dokumen {
  return {
    id: 1,
    usaha_id: 1,
    nama: 'Daftar Harga',
    nama_file: 'harga.pdf',
    tipe: 'pdf',
    ukuran: 2048,
    status: 'siap',
    alasan_gagal: null,
    jumlah_potongan: 3,
    aktif: true,
    dibuat_pada: 1700000000,
    ...patch,
  }
}

let daftarSaatIni: Dokumen[] = []

function pasangMinta() {
  mintaMock.mockImplementation(async (url: string, opsi?: { method?: string }) => {
    if (url.startsWith('/api/dokumen?')) {
      return { items: daftarSaatIni, total: daftarSaatIni.length, halaman: 1, per_halaman: 100 }
    }
    if (url === '/api/dokumen' && opsi?.method === 'POST') return dokumen({ id: 9, nama: 'baru.pdf' })
    if (url.includes('/ekstrak-sumber')) return { dibuat: 3 }
    if (url.startsWith('/api/dokumen/') && opsi?.method === 'PATCH') return {}
    if (url.startsWith('/api/dokumen/') && opsi?.method === 'DELETE') return undefined
    throw new Error(`minta tak terduga: ${url}`)
  })
}

function panggilan(method: string, awalanUrl?: string) {
  return mintaMock.mock.calls.filter((c) => {
    const [url, opsi] = c as [string, { method?: string } | undefined]
    return opsi?.method === method && (!awalanUrl || url.startsWith(awalanUrl))
  })
}

async function renderTab() {
  await act(async () => {
    render(<TabDokumen usahaId={1} />)
  })
  await screen.findByText('Daftar Harga', undefined, { timeout: 15000 })
}

beforeEach(() => {
  mintaMock.mockReset()
  daftarSaatIni = [dokumen({})]
})

describe('Tab Dokumen', () => {
  it('memuat daftar: nama, nama berkas, lencana status, jumlah potongan; gagal menampilkan alasan', async () => {
    daftarSaatIni = [
      dokumen({}),
      dokumen({
        id: 2,
        nama: 'Brosur Rusak',
        nama_file: 'brosur.pdf',
        status: 'gagal',
        alasan_gagal: 'berkas tidak terbaca',
        jumlah_potongan: 0,
      }),
    ]
    pasangMinta()
    await renderTab()

    expect(screen.getByText('harga.pdf')).toBeInTheDocument()
    expect(screen.getByText('siap')).toBeInTheDocument()
    expect(screen.getByText(/3 potongan/)).toBeInTheDocument()
    expect(screen.getByText('gagal')).toBeInTheDocument()
    expect(screen.getByText(/berkas tidak terbaca/)).toBeInTheDocument()
  })

  it('unggah mengirim POST multipart FormData (usaha_id + berkas), bukan JSON', async () => {
    pasangMinta()
    const { container } = await act(async () => render(<TabDokumen usahaId={1} />))
    await screen.findByText('Daftar Harga', undefined, { timeout: 15000 })

    const masukanBerkas = container.querySelector('input[type="file"]') as HTMLInputElement
    const berkas = new File(['isi'], 'baru.pdf', { type: 'application/pdf' })
    fireEvent.change(masukanBerkas, { target: { files: [berkas] } })

    await waitFor(() => expect(panggilan('POST', '/api/dokumen')).toHaveLength(1))
    const [, opsi] = panggilan('POST', '/api/dokumen')[0] as [string, { body: unknown }]
    expect(opsi.body).toBeInstanceOf(FormData)
    const fd = opsi.body as FormData
    expect(fd.get('usaha_id')).toBe('1')
    expect(fd.get('berkas')).toBe(berkas)
  })

  it('Hapus lewat menu ⋯ mengirim DELETE saja; sakelar aktif mengirim PATCH saja', async () => {
    daftarSaatIni = [dokumen({ aktif: false })]
    pasangMinta()
    await renderTab()

    // Sakelar: aktifkan → PATCH {aktif:true}, tanpa DELETE.
    fireEvent.click(screen.getByRole('switch', { name: /dokumen Daftar Harga/ }))
    await waitFor(() => expect(panggilan('PATCH')).toHaveLength(1))
    const [, opsiPatch] = panggilan('PATCH')[0] as [string, { body: string }]
    expect(JSON.parse(opsiPatch.body)).toEqual({ aktif: true })
    expect(panggilan('DELETE')).toHaveLength(0)

    // Menu ⋯ → Hapus → dialog permanen → DELETE, PATCH tidak bertambah.
    const pemicu = screen.getByRole('button', { name: 'Aksi lain untuk dokumen Daftar Harga' })
    fireEvent.pointerDown(pemicu, { button: 0, ctrlKey: false })
    const menu = await screen.findByRole('menu', undefined, { timeout: 15000 })
    fireEvent.click(within(menu).getByRole('menuitem', { name: /Hapus/ }))
    expect(
      await screen.findByText('Hapus dokumen "Daftar Harga" secara permanen?', undefined, { timeout: 15000 }),
    ).toBeInTheDocument()
    expect(screen.getByText(/DIHAPUS PERMANEN/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: 'Hapus' }))

    await waitFor(() => expect(panggilan('DELETE')).toHaveLength(1))
    expect(panggilan('DELETE')[0]?.[0]).toBe('/api/dokumen/1')
    expect(panggilan('PATCH')).toHaveLength(1)
  })

  it('Ekstrak Sumber Data lewat menu ⋯: dialog fokus mengirim POST ekstrak-sumber', async () => {
    pasangMinta()
    await renderTab()
    const pemicu = screen.getByRole('button', { name: 'Aksi lain untuk dokumen Daftar Harga' })
    fireEvent.pointerDown(pemicu, { button: 0, ctrlKey: false })
    const menu = await screen.findByRole('menu', undefined, { timeout: 15000 })
    fireEvent.click(within(menu).getByRole('menuitem', { name: /Ekstrak Sumber Data/ }))
    const masukan = await screen.findByPlaceholderText(/ambil tanggal, lokasi/, undefined, { timeout: 15000 })
    fireEvent.change(masukan, { target: { value: 'ambil tanggal dan kuota' } })
    fireEvent.click(screen.getByRole('button', { name: /Ekstrak sekarang/ }))
    await waitFor(() => expect(panggilan('POST', '/api/dokumen/1/ekstrak-sumber')).toHaveLength(1))
    const [, opsi] = panggilan('POST', '/api/dokumen/1/ekstrak-sumber')[0] as [string, { body: string }]
    expect(JSON.parse(opsi.body)).toEqual({ fokus: 'ambil tanggal dan kuota' })
  })

  it('dialog Ekstrak: judul pendek tetap; nama berkas panjang jadi baris terpotong bertitle penuh', async () => {
    // Nama tanpa jeda seperti berkas asli pemilik (2026-12-05) — judul
    // dialog TIDAK boleh menyisipkannya (dulu meluber keluar dialog).
    const namaPanjang = 'Struktur_Pengurus_dan_Rundown_Kopdar_Komunitas_AI_Purwokerto.pdf'
    daftarSaatIni = [dokumen({ nama: namaPanjang, nama_file: 'struktur.pdf' })]
    pasangMinta()
    await act(async () => {
      render(<TabDokumen usahaId={1} />)
    })
    await screen.findByText(namaPanjang, undefined, { timeout: 15000 })

    const pemicu = screen.getByRole('button', { name: `Aksi lain untuk dokumen ${namaPanjang}` })
    fireEvent.pointerDown(pemicu, { button: 0, ctrlKey: false })
    const menu = await screen.findByRole('menu', undefined, { timeout: 15000 })
    fireEvent.click(within(menu).getByRole('menuitem', { name: /Ekstrak Sumber Data/ }))

    // Judul dialog persis "Ekstrak Sumber Data" (heading), tanpa nama berkas.
    const judul = await screen.findByRole('heading', { name: 'Ekstrak Sumber Data' }, { timeout: 15000 })
    expect(judul).toBeInTheDocument()
    // Nama berkas tampil sebagai baris terpotong (kelas truncate) dengan
    // nama penuh di atribut title, di dalam dialog.
    const dialog = judul.closest('[role="dialog"]') as HTMLElement
    const barisNama = within(dialog).getByTitle(namaPanjang)
    expect(barisNama).toHaveClass('truncate')
    expect(barisNama).toHaveTextContent(namaPanjang)
  })
})
