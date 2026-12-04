/**
 * Benih data untuk driver `mock`.
 * Berkas peraga sudah dibuang oleh `pnpm demo:strip`; yang tersisa hanya
 * satu akun superadmin supaya aplikasi tetap bisa dijalankan tanpa backend.
 */
import type { Pengguna } from '@/lib/tipe'

/** Avatar SVG data-URI — tanpa permintaan jaringan, aman untuk CSP ketat. */
export function avatarDari(nama: string): string {
  const huruf = nama.trim().split(/\s+/).slice(0, 2).map((k) => k[0]).join('').toUpperCase()
  let h = 0
  for (const c of nama) h = (h * 31 + c.charCodeAt(0)) % 360
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80"><rect width="80" height="80" rx="40" fill="hsl(${h} 70% 88%)"/><text x="50%" y="54%" font-family="system-ui,sans-serif" font-size="30" font-weight="700" fill="hsl(${h} 55% 32%)" text-anchor="middle" dominant-baseline="middle">${huruf}</text></svg>`
  return `data:image/svg+xml,${encodeURIComponent(svg)}`
}

const SEKARANG = new Date().toISOString()

export const PENGGUNA_CONTOH: Pengguna[] = [
  {
    id: 'id-00001',
    nama: 'Edo Rabmadhani',
    email: 'edo.rabmadhani@gmail.com',
    peran: 'superadmin',
    avatar_url: avatarDari('Edo Rabmadhani'),
    telepon: null,
    jabatan: 'Pemilik',
    aktif: true,
    terakhir_masuk: SEKARANG,
    created_at: SEKARANG,
    updated_at: SEKARANG,
    deleted_at: null,
  },
]

export const KOLEKSI_CONTOH: Record<string, unknown[]> = {
  pengguna: PENGGUNA_CONTOH,
  audit: [],
}
