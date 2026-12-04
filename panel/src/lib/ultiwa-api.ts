/** Helper API ULTIWA bersama: fetch origin sama + XSRF + envelope {success,data,message}. */

export interface Daftar<T> {
  items: T[]
  total: number
  halaman: number
  per_halaman: number
}

export interface SetelanUltiwa {
  mode_jalur: 'cloud' | 'baileys' | 'campuran'
  mode_usaha: 'satu' | 'multi'
  nomor_pemilik: string | null
}

export interface Usaha {
  id: number
  nama: string
  slug: string
  aktif: boolean
}

export interface Nomor {
  id: number
  nomor: string
  jalur: 'official' | 'unofficial'
  usaha_id: number | null
  usaha_nama: string | null
  koneksi_kirim_id: number | null
  label: string | null
  dipakai_sistem_lama: boolean
  auto_reply: boolean
  status: string
}

export interface TemplatePesan {
  id: number
  usaha_id: number
  nama: string
  bahasa: string
  isi: string
  aktif: boolean
}

export interface RingkasanPercakapan {
  id: number
  nomor_id: number
  nomor: string | null
  jalur: string | null
  usaha_id: number | null
  kontak: string
  nama_kontak: string | null
  cuplikan: string | null
  terakhir_masuk_pada: number | null
  terakhir_pesan_pada: number | null
  jendela_terbuka: boolean
  jendela_kedaluwarsa_pada: number | null
  status_bot: string
}

export interface Pesan {
  id: number
  arah: 'masuk' | 'keluar'
  isi: string | null
  media: unknown
  waktu: number
}

export interface DetailPercakapan extends RingkasanPercakapan {
  pesan: Pesan[]
}

function tokenXsrf(): string | null {
  const cocok = document.cookie.match(/(?:^|; )XSRF-TOKEN=([^;]*)/)
  return cocok ? decodeURIComponent(cocok[1]!) : null
}

export async function minta<T>(jalur: string, opsi: RequestInit = {}): Promise<T> {
  const metode = (opsi.method ?? 'GET').toUpperCase()
  const xsrf = metode === 'GET' ? null : tokenXsrf()
  const resp = await fetch(`${window.location.origin}${jalur}`, {
    ...opsi,
    credentials: 'include',
    headers: {
      Accept: 'application/json',
      ...(opsi.body ? { 'Content-Type': 'application/json' } : {}),
      ...(xsrf ? { 'X-XSRF-TOKEN': xsrf } : {}),
      ...opsi.headers,
    },
  })
  if (resp.status === 204) return undefined as T
  const isi = (await resp.json()) as { success: boolean; data: T; message: string | null }
  if (!resp.ok || !isi.success) {
    throw new Error(isi.message ?? `Gagal (${resp.status})`)
  }
  return isi.data
}

export function formatWaktu(epochDetik: number | null): string {
  if (!epochDetik) return '—'
  return new Date(epochDetik * 1000).toLocaleString('id-ID', {
    day: 'numeric',
    month: 'short',
    hour: '2-digit',
    minute: '2-digit',
  })
}

export function formatJam(epochDetik: number | null): string {
  if (!epochDetik) return ''
  return new Date(epochDetik * 1000).toLocaleTimeString('id-ID', { hour: '2-digit', minute: '2-digit' })
}
