import { fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { PemilihModel } from './pemilih-model'

const MODEL = ['claude-opus-4-5', 'claude-sonnet-4-5', 'claude-haiku-4-5', 'gpt-5-codex']

function renderPemilih(props?: Partial<React.ComponentProps<typeof PemilihModel>>) {
  const onUbah = vi.fn()
  render(
    <PemilihModel nilai="" onUbah={onUbah} pilihan={MODEL} ariaLabel="Model uji" {...props} />,
  )
  return { onUbah }
}

function bukaPanel() {
  fireEvent.click(screen.getByRole('button', { name: 'Model uji' }))
  return screen.getByLabelText('Cari model')
}

describe('PemilihModel', () => {
  it('menampilkan nilai terpilih pada kolom tertutup', () => {
    renderPemilih({ nilai: 'claude-opus-4-5' })
    expect(screen.getByRole('button', { name: 'Model uji' })).toHaveTextContent('claude-opus-4-5')
    expect(screen.queryByRole('listbox')).not.toBeInTheDocument()
  })

  it('membuka panel berisi pencarian + seluruh opsi saat diklik', () => {
    renderPemilih()
    bukaPanel()
    expect(screen.getByRole('listbox')).toBeInTheDocument()
    for (const m of MODEL) {
      expect(screen.getByRole('option', { name: m })).toBeInTheDocument()
    }
  })

  it('pencarian menyaring opsi secara substring case-insensitive', () => {
    renderPemilih()
    const cari = bukaPanel()
    fireEvent.change(cari, { target: { value: 'CLAUDE' } })
    expect(screen.getByRole('option', { name: 'claude-opus-4-5' })).toBeInTheDocument()
    expect(screen.getByRole('option', { name: 'claude-haiku-4-5' })).toBeInTheDocument()
    expect(screen.queryByRole('option', { name: 'gpt-5-codex' })).not.toBeInTheDocument()
  })

  it('klik opsi memilih model itu dan menutup panel', () => {
    const { onUbah } = renderPemilih()
    bukaPanel()
    fireEvent.click(screen.getByRole('option', { name: 'claude-sonnet-4-5' }))
    expect(onUbah).toHaveBeenCalledWith('claude-sonnet-4-5')
    expect(screen.queryByRole('listbox')).not.toBeInTheDocument()
  })

  it('navigasi keyboard: panah bawah + Enter memilih opsi berikutnya', () => {
    const { onUbah } = renderPemilih()
    const cari = bukaPanel()
    fireEvent.keyDown(cari, { key: 'ArrowDown' })
    fireEvent.keyDown(cari, { key: 'Enter' })
    expect(onUbah).toHaveBeenCalledWith('claude-sonnet-4-5')
  })

  it('Escape menutup panel tanpa mengubah nilai', () => {
    const { onUbah } = renderPemilih()
    const cari = bukaPanel()
    fireEvent.keyDown(cari, { key: 'Escape' })
    expect(screen.queryByRole('listbox')).not.toBeInTheDocument()
    expect(onUbah).not.toHaveBeenCalled()
  })

  it('klik di luar komponen menutup panel', () => {
    renderPemilih()
    bukaPanel()
    expect(screen.getByRole('listbox')).toBeInTheDocument()
    fireEvent.pointerDown(document.body)
    expect(screen.queryByRole('listbox')).not.toBeInTheDocument()
  })

  it('model di luar daftar bisa dipakai lewat baris "Pakai …"', () => {
    const { onUbah } = renderPemilih()
    const cari = bukaPanel()
    fireEvent.change(cari, { target: { value: 'model-kustom-1' } })
    fireEvent.click(screen.getByRole('option', { name: /Pakai/ }))
    expect(onUbah).toHaveBeenCalledWith('model-kustom-1')
  })

  it('opsi terpilih ditandai centang dan aria-selected', () => {
    renderPemilih({ nilai: 'gpt-5-codex' })
    bukaPanel()
    const opsi = screen.getByRole('option', { name: 'gpt-5-codex' })
    expect(opsi).toHaveAttribute('aria-selected', 'true')
    expect(screen.getByRole('option', { name: 'claude-opus-4-5' })).toHaveAttribute('aria-selected', 'false')
  })

  it('daftar kosong menampilkan petunjuk, bukan panel kosong', () => {
    renderPemilih({ pilihan: [] })
    bukaPanel()
    expect(screen.getByText(/Belum ada model terdeteksi/)).toBeInTheDocument()
  })
})
