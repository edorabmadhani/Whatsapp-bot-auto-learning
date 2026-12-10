import { useEffect, useState } from 'react'

export const KONTAK = 'edo.rabmadhani@gmail.com'

export function KerangkaPublik({ judul, children }: { judul: string; children: React.ReactNode }) {
  return (
    <main className="mx-auto min-h-dvh w-full max-w-3xl px-5 py-10">
      <nav className="mb-8 flex flex-wrap gap-4 text-sm font-semibold">
        <a href="/landing" className="hover:underline">BotWA</a>
        <a href="/harga" className="hover:underline">Harga</a>
        <a href="/syarat" className="hover:underline">Syarat</a>
        <a href="/privasi" className="hover:underline">Privasi</a>
        <a href="/status" className="hover:underline">Status</a>
        <a href="/bantuan" className="hover:underline">Bantuan</a>
        <a href="/masuk" className="hover:underline">Masuk</a>
      </nav>
      <h1 className="text-3xl font-extrabold tracking-tight">{judul}</h1>
      <div className="mt-6 space-y-4 text-sm leading-6">{children}</div>
      <footer className="mt-12 text-xs text-muted-foreground">
        BotWA by TERRATAI - Komunitas AI Indonesia — beta tertutup. Kontak: <a className="underline" href={`mailto:${KONTAK}`}>{KONTAK}</a>
      </footer>
    </main>
  )
}

export interface PaketPublik {
  id: number
  nama: string
  limit_nomor: number
  limit_anggota: number
  limit_ai_per_bulan: number
  limit_dokumen: number
  limit_grup: number
  harga_bulanan: number | null
  harga_label: string
}

export function usePaketPublik() {
  const [paket, setPaket] = useState<PaketPublik[]>([])
  useEffect(() => {
    fetch('/api/publik/paket')
      .then((r) => r.json())
      .then((j) => setPaket(j?.data?.items ?? []))
      .catch(() => setPaket([]))
  }, [])
  return paket
}

export function DaftarPaket() {
  const paket = usePaketPublik()
  if (paket.length === 0) return <p>Memuat paket…</p>
  return (
    <div className="grid gap-4 sm:grid-cols-3">
      {paket.map((p) => (
        <section key={p.id} className="rounded-xl border p-4">
          <h2 className="text-lg font-bold">{p.nama}</h2>
          <p className="mt-1 font-semibold">{p.harga_label}</p>
          <ul className="mt-3 list-disc space-y-1 pl-5">
            <li>{p.limit_nomor} nomor WhatsApp</li>
            <li>{p.limit_anggota} anggota</li>
            <li>{p.limit_ai_per_bulan} panggilan AI platform/bulan (atau BYOK)</li>
            <li>{p.limit_dokumen} dokumen pengetahuan</li>
            <li>{p.limit_grup} grup</li>
          </ul>
        </section>
      ))}
    </div>
  )
}
