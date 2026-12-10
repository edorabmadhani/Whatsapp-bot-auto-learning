import { createFileRoute } from '@tanstack/react-router'
import { DaftarPaket, KerangkaPublik, KONTAK } from '@/components/publik'

function Landing() {
  return (
    <KerangkaPublik judul="BotWA by TERRATAI - Komunitas AI Indonesia">
      <p>
        Kelola percakapan WhatsApp official dan unofficial, bank jawaban, dan auto-reply AI
        dalam satu panel multi-anggota. Saat ini BotWA berjalan sebagai <strong>beta tertutup</strong>:
        pendaftaran dibuka lewat undangan/allowlist admin.
      </p>
      <p>
        Cara ikut beta: masuk dengan akun Google, lalu tunggu persetujuan admin. Setelah
        disetujui Anda bisa membuat usaha dan mencoba <strong>trial Starter 14 hari</strong>.
        Pembayaran setelah trial dilakukan manual lewat admin (tanpa kartu kredit).
      </p>
      <DaftarPaket />
      <p>
        Butuh akses beta atau bantuan? Hubungi{' '}
        <a className="underline" href={`mailto:${KONTAK}`}>{KONTAK}</a> atau isi{' '}
        <a className="underline" href="/bantuan">formulir bantuan</a>.
      </p>
    </KerangkaPublik>
  )
}

export const Route = createFileRoute('/landing')({ component: Landing })
