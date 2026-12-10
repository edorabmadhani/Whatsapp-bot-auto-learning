import { createFileRoute } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { KerangkaPublik } from '@/components/publik'

function Menunggu() {
  const [data, setData] = useState<{ status?: string; pesan?: string } | null>(null)
  useEffect(() => {
    const ambil = () =>
      fetch('/api/saya/status-pendaftaran')
        .then((r) => (r.ok ? r.json() : null))
        .then((j) => setData(j?.data ?? { status: 'belum_masuk', pesan: 'Silakan masuk dengan akun Google dulu.' }))
        .catch(() => undefined)
    void ambil()
    const t = setInterval(ambil, 15000)
    return () => clearInterval(t)
  }, [])
  return (
    <KerangkaPublik judul="Menunggu Persetujuan">
      <p>Status: <strong>{data?.status ?? 'memuat…'}</strong></p>
      <p>{data?.pesan}</p>
      {data?.status === 'diizinkan' ? <p><a className="underline" href="/">Lanjut membuat usaha</a></p> : null}
      {data?.status === 'belum_masuk' ? <p><a className="underline" href="/masuk">Masuk dengan Google</a></p> : null}
    </KerangkaPublik>
  )
}

export const Route = createFileRoute('/menunggu')({ component: Menunggu })
