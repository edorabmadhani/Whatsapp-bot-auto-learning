import { createFileRoute } from '@tanstack/react-router'
import { KerangkaPublik } from '@/components/publik'

const PASAL: Array<[string, string]> = [
  ['Ruang lingkup & beta tertutup', 'ULTIWA adalah panel WhatsApp SaaS untuk mengelola percakapan usaha. Layanan saat ini berstatus beta tertutup: akses terbatas lewat undangan/allowlist, fitur dapat berubah, dan tidak ada jaminan SLA selama beta.'],
  ['Akun', 'Pengguna masuk dengan akun Google dan bertanggung jawab atas keamanan akun serta aktivitas anggotanya.'],
  ['Pembayaran manual', 'Tagihan dibayar manual melalui kanal yang ditunjuk admin dan aktivasi dilakukan setelah verifikasi. Keterlambatan dapat menyebabkan mode terbatas atau penangguhan, tanpa menghapus data.'],
  ['Larangan spam & blast', 'Dilarang mengirim pesan massal tanpa persetujuan penerima, spam, atau penyalahgunaan lain. Pelanggaran dapat menyebabkan penangguhan segera.'],
  ['Risiko nomor unofficial', 'Jalur WhatsApp unofficial berisiko dibatasi atau diblokir oleh WhatsApp. Risiko ini ditanggung pengguna.'],
  ['Kuota AI & BYOK', 'Kuota AI platform mengikuti paket. Penggunaan BYOK memakai kredensial dan limit penyedia AI milik pengguna sendiri.'],
  ['Data tenant & ekspor', 'Data usaha tetap milik tenant. Ekspor data tersedia lewat panel selama akun aktif.'],
  ['Penangguhan', 'Admin dapat menangguhkan akun/usaha karena pelanggaran, penyalahgunaan, atau tunggakan.'],
  ['Batas tanggung jawab', 'Sepanjang diizinkan hukum, tanggung jawab ULTIWA terbatas dan tidak mencakup kerugian tidak langsung atau pemblokiran nomor oleh WhatsApp.'],
  ['Perubahan syarat', 'Syarat dapat diperbarui; versi yang disetujui pengguna tercatat beserta waktunya.'],
]

function Syarat() {
  return (
    <KerangkaPublik judul="Syarat Layanan">
      <p className="rounded-lg border p-3 font-semibold">
        DRAF versi draf-2026-12-09 — menunggu persetujuan final pemilik. Bukan nasihat hukum.
      </p>
      {PASAL.map(([judul, isi], i) => (
        <section key={judul}>
          <h2 className="font-bold">Pasal {i + 1} — {judul}</h2>
          <p>{isi}</p>
        </section>
      ))}
    </KerangkaPublik>
  )
}

export const Route = createFileRoute('/syarat')({ component: Syarat })
