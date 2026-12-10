import { createFileRoute } from '@tanstack/react-router'
import { KerangkaPublik, KONTAK } from '@/components/publik'

const PASAL: Array<[string, string]> = [
  ['Data yang dikumpulkan', 'Data akun Google (nama, email), isi percakapan WhatsApp yang diproses panel, dokumen yang diunggah tenant, dan log teknis untuk operasional/keamanan.'],
  ['Tujuan pemrosesan', 'Menyediakan layanan, autentikasi, dukungan, penagihan manual, dan keamanan.'],
  ['Peran', 'Tenant adalah pengendali data percakapannya; ULTIWA memproses atas instruksi tenant. Tenant bertanggung jawab atas dasar hukum komunikasi dengan pelanggannya.'],
  ['Retensi', 'Data disimpan selama akun aktif. Masa retensi setelah penonaktifan ditetapkan pemilik pada teks final.'],
  ['Hak ekspor & hapus', 'Pengguna dapat meminta ekspor atau penghapusan data lewat panel atau kontak bantuan, tunduk pada kewajiban hukum.'],
  ['Pihak ketiga', 'Data dapat diproses penyedia infrastruktur, penyedia AI (platform/BYOK), dan WhatsApp sesuai kebutuhan layanan. Data pribadi tidak dijual.'],
  ['Keamanan', 'Langkah teknis dan organisasi yang wajar diterapkan; tidak ada sistem yang sepenuhnya aman.'],
]

function Privasi() {
  return (
    <KerangkaPublik judul="Kebijakan Privasi">
      <p className="rounded-lg border p-3 font-semibold">
        DRAF versi draf-2026-12-09 — menunggu persetujuan final pemilik. Bukan nasihat hukum.
      </p>
      {PASAL.map(([judul, isi], i) => (
        <section key={judul}>
          <h2 className="font-bold">Pasal {i + 1} — {judul}</h2>
          <p>{isi}</p>
        </section>
      ))}
      <p>Kontak privasi: <a className="underline" href={`mailto:${KONTAK}`}>{KONTAK}</a></p>
    </KerangkaPublik>
  )
}

export const Route = createFileRoute('/privasi')({ component: Privasi })
