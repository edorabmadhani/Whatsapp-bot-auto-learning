import { createFileRoute, Navigate } from '@tanstack/react-router'

function KeUltiwa() {
  return <Navigate to="/pengaturan/ultiwa" />
}

export const Route = createFileRoute('/_app/pengaturan/')({ component: KeUltiwa })
