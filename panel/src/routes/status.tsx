import { createFileRoute } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { KerangkaPublik } from '@/components/publik'

function Status() {
  const [data, setData] = useState<{ status?: string; pendaftaran?: string; sla?: string } | null>(null)
  useEffect(() => {
    fetch('/api/publik/status').then((r) => r.json()).then((j) => setData(j?.data ?? null)).catch(() => setData(null))
  }, [])
  return (
    <KerangkaPublik judul="Status Layanan">
      <p>Status: <strong>{data?.status ?? 'memuat…'}</strong></p>
      <p>Pendaftaran: <strong>{data?.pendaftaran ?? '…'}</strong></p>
      <p>{data?.sla}</p>
    </KerangkaPublik>
  )
}

export const Route = createFileRoute('/status')({ component: Status })
