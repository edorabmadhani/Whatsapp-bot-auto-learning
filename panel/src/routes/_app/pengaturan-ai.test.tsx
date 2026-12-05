import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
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

// Komponen route dimuat lazy; di VM bersama ini pemuatan pertamanya bisa
// lambat, jadi batas waktu per test dilonggarkan khusus berkas ini.
vi.setConfig({ testTimeout: 30000 })

const Halaman = (
  Route as unknown as { options: { component: React.ComponentType } }
).options.component

const MODEL_KURASI = ['model-alpha', 'model-beta', 'model-gamma']

function provider(aktif: boolean, modelTersimpan: string[] = []): ProviderAi {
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
    daftar_model: modelTersimpan,
    sumber_model: modelTersimpan.length ? 'kurasi' : null,
    model_dideteksi_pada: modelTersimpan.length ? 1764900000 : null,
    status_koneksi: 'terhubung',
    aktif,
    transport_chat: 'anthropic',
    bisa_chat: true,
    oauth_terkonfigurasi: true,
    preset_label: 'Claude',
    oauth_varian: 'manual',
    oauth_alasan_belum: null,
  }
}

function pasangMinta(aktif: boolean, denganFungsi = false, modelTersimpan: string[] = []) {
  mintaMock.mockImplementation(async (url: string, opsi?: { method?: string }) => {
    if (url.startsWith('/api/provider-ai?')) return { items: [provider(aktif, modelTersimpan)] }
    if (url === '/api/fungsi-ai') {
      if (opsi?.method === 'PUT') return {}
      return {
        items: denganFungsi ? [{ fungsi: 'balas', provider_ai_id: 7, model: '' }] : [],
      }
    }
    if (url === '/api/provider-ai/7/deteksi-model') return { model: MODEL_KURASI, sumber: 'kurasi' }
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
  // Nama provider juga muncul sebagai <option> di Fungsi AI — pakai tombol
  // menu ⋯ (unik per kartu) sebagai penanda halaman selesai dimuat.
  await screen.findByRole('button', { name: 'Aksi lain untuk Claude Uji' }, { timeout: 15000 })
}

/** Menu ⋯ Radix membuka lewat pointerdown pada pemicunya. */
async function bukaMenuAksi() {
  const pemicu = await screen.findByRole('button', { name: 'Aksi lain untuk Claude Uji' }, { timeout: 15000 })
  fireEvent.pointerDown(pemicu, { button: 0, ctrlKey: false })
  return screen.findByRole('menu', undefined, { timeout: 15000 })
}

function panggilan(method: string) {
  return mintaMock.mock.calls.filter(
    (c) => (c[1] as { method?: string } | undefined)?.method === method,
  )
}

beforeEach(() => {
  mintaMock.mockReset()
})

describe('Pengaturan AI — Nonaktifkan ≠ Hapus (lewat menu ⋯)', () => {
  it('menu ⋯ memuat Nonaktifkan DAN Hapus sebagai item terpisah', async () => {
    pasangMinta(true)
    await renderHalaman()

    const menu = await bukaMenuAksi()
    expect(within(menu).getByRole('menuitem', { name: /Nonaktifkan/ })).toBeInTheDocument()
    expect(within(menu).getByRole('menuitem', { name: /Hapus/ })).toBeInTheDocument()
    expect(within(menu).getByRole('menuitem', { name: /Putuskan/ })).toBeInTheDocument()
    expect(within(menu).getByRole('menuitem', { name: /Hubungkan ulang/ })).toBeInTheDocument()
  })

  it('Nonaktifkan membuka dialog nonaktif dan hanya mengirim PATCH aktif=false', async () => {
    pasangMinta(true)
    await renderHalaman()

    const menu = await bukaMenuAksi()
    fireEvent.click(within(menu).getByRole('menuitem', { name: /Nonaktifkan/ }))

    // Judul + isi dialog harus bicara NONAKTIF (token tersimpan), bukan hapus.
    expect(await screen.findByText('Nonaktifkan provider "Claude Uji"?', undefined, { timeout: 15000 })).toBeInTheDocument()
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

    const menu = await bukaMenuAksi()
    fireEvent.click(within(menu).getByRole('menuitem', { name: /Hapus/ }))

    expect(await screen.findByText('Hapus provider "Claude Uji" secara permanen?', undefined, { timeout: 15000 })).toBeInTheDocument()
    expect(screen.getByText(/DIHAPUS PERMANEN/)).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: 'Hapus' }))

    await waitFor(() => expect(panggilan('DELETE')).toHaveLength(1))
    expect(panggilan('DELETE')[0]?.[0]).toBe('/api/provider-ai/7')
    expect(panggilan('PATCH')).toHaveLength(0)
  })

  it('provider nonaktif menampilkan Aktifkan di menu yang mengirim PATCH aktif=true', async () => {
    pasangMinta(false)
    await renderHalaman()

    const menu = await bukaMenuAksi()
    expect(within(menu).queryByRole('menuitem', { name: /Nonaktifkan/ })).not.toBeInTheDocument()
    fireEvent.click(within(menu).getByRole('menuitem', { name: /Aktifkan/ }))

    await waitFor(() => expect(panggilan('PATCH')).toHaveLength(1))
    const [, opsi] = panggilan('PATCH')[0] as [string, { body: string }]
    expect(JSON.parse(opsi.body)).toEqual({ aktif: true })
    expect(panggilan('DELETE')).toHaveLength(0)
  })
})

describe('Pengaturan AI — daftar model ringkas, tanpa dinding chip', () => {
  it('hasil deteksi tampil sebagai ringkasan satu baris; daftar baru muncul setelah "Lihat daftar"', async () => {
    pasangMinta(true)
    await renderHalaman()

    fireEvent.click(screen.getByRole('button', { name: /Deteksi model/ }))

    // Ringkasan ringkas: jumlah + sumber, BUKAN chip untuk tiap model.
    expect(await screen.findByText(/3 model · sumber: kurasi/, undefined, { timeout: 15000 })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'model-alpha' })).not.toBeInTheDocument()
    expect(screen.queryByText('model-beta')).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /Lihat daftar/ }))
    expect(await screen.findByRole('button', { name: /model-alpha/ })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /model-gamma/ })).toBeInTheDocument()

    // Klik baris daftar memilih model itu untuk tes.
    fireEvent.click(screen.getByRole('button', { name: /model-beta/ }))
    expect(screen.getByRole('button', { name: 'Model untuk tes Claude Uji' })).toHaveTextContent('model-beta')
  })

  it('pemilih model Fungsi AI adalah combobox: cari + pilih mengisi model fungsi balas', async () => {
    pasangMinta(true, true)
    await renderHalaman()

    // Deteksi dulu agar daftar model tersedia untuk pemilih.
    fireEvent.click(screen.getByRole('button', { name: /Deteksi model/ }))
    await screen.findByText(/3 model · sumber: kurasi/, undefined, { timeout: 15000 })

    const pemilih = screen.getByRole('button', { name: 'Model untuk fungsi balas' })
    fireEvent.click(pemilih)
    const cari = await screen.findByLabelText('Cari model')
    fireEvent.change(cari, { target: { value: 'gamma' } })
    fireEvent.click(await screen.findByRole('option', { name: 'model-gamma' }))
    expect(pemilih).toHaveTextContent('model-gamma')

    // Simpan mengirim PUT dengan model terpilih.
    const barisBalas = pemilih.closest('div.grid') as HTMLElement
    fireEvent.click(within(barisBalas).getByRole('button', { name: /Simpan/ }))
    await waitFor(() => expect(panggilan('PUT')).toHaveLength(1))
    const [, opsi] = panggilan('PUT')[0] as [string, { body: string }]
    expect(JSON.parse(opsi.body)).toMatchObject({ fungsi: 'balas', provider_ai_id: 7, model: 'model-gamma' })
  })

  it('provider belum bisa chat: opsi berlabel dan peringatan tampil di baris Fungsi AI', async () => {
    const p = provider(true)
    p.nama = 'Codex Uji'
    p.jenis_preset = 'codex'
    p.preset_label = 'ChatGPT'
    p.transport_chat = 'codex_responses'
    p.bisa_chat = false
    mintaMock.mockImplementation(async (url: string, opsi?: { method?: string }) => {
      if (url.startsWith('/api/provider-ai?')) return { items: [p] }
      if (url === '/api/fungsi-ai') {
        if (opsi?.method === 'PUT') return {}
        return {
          items: [
            {
              fungsi: 'balas',
              provider_ai_id: 7,
              model: 'gpt-x',
              bisa_chat: false,
              peringatan: 'Provider Codex Uji belum bisa chat (transport codex_responses belum terimplementasi)',
            },
          ],
        }
      }
      throw new Error(`minta tak terduga: ${url}`)
    })
    await act(async () => {
      render(<Halaman />)
    })
    await screen.findByRole('button', { name: 'Aksi lain untuk Codex Uji' }, { timeout: 15000 })

    // Opsi provider di select Fungsi AI membawa label kapabilitas.
    const pilih = screen.getByRole('combobox', { name: 'Provider untuk fungsi balas' })
    expect(within(pilih as HTMLElement).getByRole('option', { name: /belum bisa chat/ })).toBeInTheDocument()
    // Peringatan server tampil di baris fungsi (bukan ranjau senyap).
    expect(await screen.findByText(/belum bisa chat \(transport codex_responses/)).toBeInTheDocument()
  })

  it('tidak ada datalist bawaan browser di halaman', async () => {
    pasangMinta(true)
    await renderHalaman()
    expect(document.querySelector('datalist')).toBeNull()
  })

  it('model tersimpan di server tampil lagi saat halaman dimuat, tanpa klik Deteksi model', async () => {
    pasangMinta(true, true, MODEL_KURASI)
    await renderHalaman()

    // Ringkasan deteksi langsung muncul dari data server — tidak ada
    // panggilan deteksi-model sama sekali.
    expect(await screen.findByText(/3 model · sumber: kurasi/, undefined, { timeout: 15000 })).toBeInTheDocument()
    expect(
      mintaMock.mock.calls.some((c) => String(c[0]).includes('deteksi-model')),
    ).toBe(false)

    // Combobox Fungsi AI langsung berisi model tersimpan.
    const pemilih = screen.getByRole('button', { name: 'Model untuk fungsi balas' })
    fireEvent.click(pemilih)
    fireEvent.click(await screen.findByRole('option', { name: 'model-beta' }))
    expect(pemilih).toHaveTextContent('model-beta')
  })
})
