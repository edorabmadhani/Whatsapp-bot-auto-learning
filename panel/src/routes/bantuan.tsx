import { createFileRoute } from '@tanstack/react-router'
import { useState } from 'react'
import { KerangkaPublik, KONTAK } from '@/components/publik'

function Bantuan() {
  const [hasil, setHasil] = useState('')
  async function kirim(e: React.FormEvent<HTMLFormElement>) {
    e.preventDefault()
    const f = new FormData(e.currentTarget)
    const r = await fetch('/api/publik/bantuan', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        nama: f.get('nama'), email: f.get('email'),
        subjek: f.get('subjek'), pesan: f.get('pesan'),
      }),
    })
    setHasil(r.ok ? 'Tiket bantuan tercatat. Admin akan menindaklanjuti lewat email.' : 'Gagal mengirim. Coba lagi atau email admin.')
  }
  const kelas = 'w-full rounded-lg border bg-transparent px-3 py-2'
  return (
    <KerangkaPublik judul="Bantuan">
      <p>Isi formulir ini atau email <a className="underline" href={`mailto:${KONTAK}`}>{KONTAK}</a>.</p>
      <form onSubmit={kirim} className="space-y-3">
        <input name="nama" required placeholder="Nama" className={kelas} />
        <input name="email" type="email" required placeholder="Email" className={kelas} />
        <input name="subjek" required placeholder="Subjek" className={kelas} />
        <textarea name="pesan" required placeholder="Pesan" rows={5} className={kelas} />
        <button type="submit" className="rounded-lg border px-4 py-2 font-semibold">Kirim tiket</button>
      </form>
      {hasil ? <p>{hasil}</p> : null}
    </KerangkaPublik>
  )
}

export const Route = createFileRoute('/bantuan')({ component: Bantuan })
