import { createFileRoute, Navigate } from '@tanstack/react-router'

function KeBot() {
  return <Navigate to="/pengaturan/bot" />
}

export const Route = createFileRoute('/_app/pengaturan/')({ component: KeBot })
