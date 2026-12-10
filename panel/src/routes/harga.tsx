import { createFileRoute } from '@tanstack/react-router'
import { DaftarPaket, KerangkaPublik } from '@/components/publik'

function Harga() {
  return (
    <KerangkaPublik judul="Paket & Harga">
      <p>
        Semua paket mulai dengan trial Starter 14 hari. Harga final sedang ditetapkan pemilik;
        paket tanpa harga tampil sebagai "Hubungi admin". Pembayaran manual lewat admin,
        aktivasi dan perpanjangan tercatat sebagai invoice.
      </p>
      <DaftarPaket />
    </KerangkaPublik>
  )
}

export const Route = createFileRoute('/harga')({ component: Harga })
