/** Helper API ULTIWA bersama: fetch origin sama + XSRF + envelope {success,data,message}. */
import { GalatApi, galatDariStatus } from '@/lib/tipe'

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
  autoreply_kata_handoff: string[]
  autoreply_jeda_detik: number
}

export interface ProviderAi {
  id: number
  nama: string
  metode_auth: 'api_key' | 'oauth'
  jenis_preset: string | null
  base_url: string | null
  api_key: string | null
  oauth_access: string | null
  oauth_refresh: string | null
  oauth_kedaluwarsa_pada: number | null
  akun_email: string | null
  akun_nama: string | null
  terakhir_cek_pada: number | null
  daftar_model: string[]
  sumber_model: string | null
  model_dideteksi_pada: number | null
  status_koneksi: string
  aktif: boolean
  transport_chat: string
  bisa_chat: boolean
  oauth_terkonfigurasi: boolean
  preset_label: string | null
  oauth_varian: 'manual' | 'server' | null
  oauth_alasan_belum: string | null
}

export interface FungsiAi {
  fungsi: string
  provider_ai_id: number | null
  model: string | null
  bisa_chat?: boolean | null
  peringatan?: string | null
}

export interface BankJawaban {
  id: number
  usaha_id: number
  pemicu: string
  jawaban: string
  kata_unit: string | null
  aktif: boolean
}

export interface Dokumen {
  id: number
  usaha_id: number
  nama: string
  nama_file: string
  tipe: string
  ukuran: number
  status: 'antre' | 'memproses' | 'siap' | 'gagal'
  alasan_gagal: string | null
  jumlah_potongan: number
  aktif: boolean
  dibuat_pada: number
}

export interface PotonganDokumen {
  id: number
  urutan: number
  judul_seksi: string | null
  isi: string
}

export interface GrupSinonim {
  id: number
  usaha_id: number | null
  label: string
  kata: string[]
  varian_typo: string[]
  sumber: string
  aktif: boolean
}

export interface KandidatSinonim {
  kata: string
  sumber: 'dasar' | 'usaha' | 'dokumen' | 'ai'
}

export interface KataKosakata {
  kata: string
  frekuensi_dokumen: number
  frekuensi_chat: number
  punya_grup: boolean
}

export interface TakTerjawab {
  id: number
  teks: string
  sumber: string
  jumlah_kejadian: number
  status: string
  saran_typo: string | null
}

export interface UsulanSinonim {
  id: number
  label: string
  kata: string[]
  sumber: string
  status: string
  dibuat_pada: number
}

export interface SumberData {
  id: number
  usaha_id: number
  nama: string
  jenis: 'mcp' | 'http' | 'dokumen'
  url: string
  token: string | null
  aktif: boolean
}

export interface UsulanSumberData {
  id: number
  usaha_id: number
  dokumen_id: number
  nama_dokumen: string | null
  potongan_id: number | null
  kunci: string
  label: string
  nilai: string
  kutipan_sumber: string
  kutipan_valid: boolean
  fokus: string | null
  status: string
  dibuat_pada: number
  diputuskan_pada: number | null
}

export interface FaktaSumberData {
  id: number
  usaha_id: number
  sumber_data_id: number
  kunci: string
  label: string
  nilai: string
  dokumen_id: number | null
  nama_dokumen: string | null
  potongan_id: number | null
  kutipan_sumber: string | null
  perlu_ditinjau: boolean
  aktif: boolean
  dibuat_pada: number
}

export interface LogAutoreply {
  id: number
  percakapan_id: number
  pesan_id: number | null
  keputusan: string
  alasan: string
  skor_bank: number | null
  waktu: number
}

export interface LogError {
  id: number
  dibuat_pada: number
  level: 'error' | 'peringatan' | 'info' | string
  sumber: string
  pesan: string
  konteks: Record<string, unknown> | null
  usaha_id: number | null
  nomor_id: number | null
  sudah_dibaca: boolean
}

export interface RingkasanLogError {
  belum_dibaca: number
  error_belum_dibaca: number
  total: number
}

export interface SerahTerima {
  id: number
  percakapan_id: number
  kontak: string
  alasan: string
  kata_pemicu: string | null
  waktu: number
  diberitahu_pada: number | null
}

export interface SesiLatihan {
  id: number
  usaha_id: number
  jadwal_id: number | null
  mode: 'latihan' | 'ujian'
  topik: string | null
  status: 'berjalan' | 'selesai'
  skor: number | null
  lulus: boolean | null
  ringkasan_juri: string | null
  jumlah_giliran: number
  dibuat_pada: number
  selesai_pada: number | null
}

export interface PesanLatihan {
  id: number
  peran: 'siswa' | 'cs' | 'juri'
  isi: string
  skor_giliran: number | null
  waktu: number
}

export interface UsulanBank {
  id: number
  sesi_id: number
  pemicu: string
  jawaban: string
  kata_unit: string | null
  status: 'menunggu' | 'disetujui' | 'ditolak'
  bank_jawaban_id: number | null
}

export interface JadwalLatihan {
  id: number
  usaha_id: number
  mode: 'latihan' | 'ujian'
  topik: string | null
  jumlah_giliran: number
  jenis: 'interval' | 'harian'
  interval_jam: number | null
  jam_harian: string | null
  aktif: boolean
  kegagalan_beruntun: number
  terakhir_jalan_pada: number | null
  berikutnya_jalan_pada: number | null
}

export interface DetailLatihan extends SesiLatihan {
  pesan: PesanLatihan[]
  usulan: UsulanBank[]
}

export interface Grup {
  id: number
  nomor_id: number
  nomor: string | null
  jalur: string | null
  usaha_id: number | null
  usaha_nama: string | null
  jid: string
  nama: string
  direkam: boolean
  jam_terbit: string | null
  template_report: string | null
  gaya_bahasa: string | null
  aktif: boolean
  jumlah_pesan: number
}

export interface PesanGrup {
  id: number
  grup_id: number
  pengirim: string
  nama_pengirim: string | null
  isi: string | null
  waktu: number
}

export type StatusReport = 'draf' | 'menunggu' | 'disetujui' | 'ditolak' | 'terkirim' | 'gagal'

export interface ReportGrup {
  id: number
  grup_id: number
  grup_nama: string | null
  grup_jid: string | null
  nomor: string | null
  periode_mulai: number
  periode_selesai: number
  isi: string
  status: StatusReport
  dibuat_pada: number
  disetujui_pada: number | null
  dikirim_pada: number | null
  galat: string | null
}

export interface Usaha {
  id: number
  nama: string
  slug: string
  aktif: boolean
}

export interface Persona {
  id: number
  usaha_id: number
  nama: string
  karakter: string
  gaya_bahasa: string
  instruksi_wajib: string | null
  larangan: string | null
}

/** Satu tempelan usaha pada nomor (pivot multi-usaha). */
export interface TempelanUsaha {
  id: number
  nama: string | null
  utama: boolean
}

export interface Nomor {
  id: number
  nomor: string
  jalur: 'official' | 'unofficial'
  usaha_id: number | null
  usaha_nama: string | null
  /** Semua usaha yang ditempel (utama lebih dulu). usaha_id di atas
   * tetap usaha utama (cermin) demi kompatibilitas. */
  usaha?: TempelanUsaha[]
  /** Hanya dipakai saat PATCH: himpunan tempelan baru + utama-nya. */
  usaha_ids?: number[]
  usaha_utama_id?: number | null
  koneksi_kirim_id: number | null
  label: string | null
  dipakai_sistem_lama: boolean
  auto_reply: boolean
  aktif: boolean
  status: string
  status_koneksi?: string
  /** True bila nomor punya riwayat percakapan — Hapus hanya menandainya
   * terputus (riwayat dipertahankan), bukan menghilangkan barisnya. */
  punya_percakapan?: boolean
}

export interface StatusUnofficial {
  nomor: string
  status: string
  qr: string | null
  pairing_code: string | null
  status_pada: number | null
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
  let resp: Response
  try {
    resp = await fetch(`${window.location.origin}${jalur}`, {
      ...opsi,
      credentials: 'include',
      headers: {
        Accept: 'application/json',
        ...(opsi.body && !(opsi.body instanceof FormData)
          ? { 'Content-Type': 'application/json' }
          : {}),
        ...(xsrf ? { 'X-XSRF-TOKEN': xsrf } : {}),
        ...opsi.headers,
      },
    })
  } catch (e) {
    throw new GalatApi('Tidak dapat terhubung ke server. Periksa koneksi internet Anda.', 0, e)
  }
  if (resp.status === 204) return undefined as T
  // Balasan non-JSON (mis. 429/502 dari proxy atau tunnel) tetap jadi pesan yang jelas.
  let isi: { success: boolean; data: T; message: string | null } | null = null
  try {
    isi = (await resp.json()) as { success: boolean; data: T; message: string | null }
  } catch {
    isi = null
  }
  if (!resp.ok || !isi || !isi.success) {
    // Pesan server (4xx) sudah berbahasa Indonesia dan spesifik: 402 limit paket,
    // 403 pendaftaran tertutup, 429 terlalu sering. Tanpa pesan → pesan baku per status.
    const galat = galatDariStatus(resp.status, isi)
    throw resp.status < 500 && isi?.message ? new GalatApi(isi.message, resp.status, isi) : galat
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

export interface RingkasanData {
  hari_ini: { pesan_masuk: number; dijawab_bank: number; dijawab_ai: number; handoff: number }
  nomor: Array<{
    id: number
    nomor: string
    jalur: string
    status: string
    usaha_id: number | null
    label: string | null
    auto_reply: boolean
  }>
  report_menunggu: {
    jumlah: number
    daftar: Array<{
      id: number
      grup_id: number
      grup_nama: string | null
      status: string
      dibuat_pada: number
      periode_mulai: number
      periode_selesai: number
    }>
  }
}

export interface TokenMcp {
  id: number
  nama: string
  cakupan: string
  kedaluwarsa_pada: number | string | null
  terlindungi: boolean
  terakhir_dipakai_pada: number | string | null
  dicabut_pada: number | string | null
}

export interface TokenOauth {
  id: number
  cakupan: string
  dibuat_pada: number
  kedaluwarsa_pada: number
  terakhir_dipakai_pada: number | null
  dicabut_pada: number | null
  berlaku: boolean
}

export interface KlienOauth {
  id: number
  client_id: string
  nama: string
  redirect_uris: string[]
  cakupan: string
  terlindungi: boolean
  dibuat_pada: number
  dicabut_pada: number | null
  token: TokenOauth[]
}

/** Paket langganan (seed: Starter, Pro, …). */
export interface PaketInfo {
  id: number
  nama: string
  harga_bulanan?: number | null
  limit_nomor: number
  limit_anggota: number
  limit_ai_per_bulan: number
  limit_dokumen: number
  limit_grup: number
}

/** Ringkasan paket + pemakaian satu usaha (`GET /api/usaha/{id}/pemakaian`). */
export interface RingkasanPemakaian {
  usaha_id: number
  status_tenant: string
  mode_terbatas: boolean
  alasan_terbatas: string | null
  paket: (PaketInfo & { aktif?: boolean }) | null
  periode: string
  pemakaian: {
    pesan_masuk: number
    pesan_keluar: number
    panggilan_ai: number
    token_ai: number
    nomor: number
    anggota: number
    dokumen: number
    grup: number
  }
  sisa_ai: number | null
  trial_berakhir_pada: number | null
  langganan_berakhir_pada: number | null
}

/** Baris tenant di panel platform (`GET /api/platform/tenant`). */
export interface TenantPlatform extends RingkasanPemakaian {
  nama: string
  slug: string
  aktif: boolean
  owner: string[]
  /** Hanya pada `/api/platform/jatuh-tempo`. */
  berakhir_pada?: number
  sisa_hari?: number
  nomor_terhubung?: number
  nomor_aktif?: number
  wa_terverifikasi?: boolean
}

/** KPI satu layar superadmin (`GET /api/platform/ringkasan`). */
export interface RingkasanPlatform {
  waktu_server: number
  periode: string
  pengguna: {
    total: number
    superadmin: number
    belum_punya_usaha: number
    menunggu_persetujuan: number
    ditangguhkan: number
    baru_7_hari: number
  }
  tenant: {
    total: number
    trial_aktif: number
    aktif: number
    tunggakan: number
    ditangguhkan: number
    mode_terbatas: number
    jatuh_tempo_30_hari: number
    wa_terverifikasi: number
  }
  keuangan: {
    mrr_diketahui: number
    tenant_aktif_tanpa_harga: number
    paket_tanpa_harga: number
    invoice_terbit: number
    invoice_terbit_jumlah: number
    invoice_terbit_tanpa_jumlah: number
    invoice_lunas_total: number
    invoice_lunas_jumlah: number
  }
  operasional: {
    nomor_total: number
    nomor_terhubung: number
    nomor_aktif: number
    tiket_terbuka: number
    pesan_masuk_bulan_ini: number
    pesan_keluar_bulan_ini: number
    panggilan_ai_bulan_ini: number
  }
  sistem: { mode_pendaftaran: string; allowlist: number }
}

/** Baris pengguna terdaftar di panel platform (`GET /api/platform/pengguna`). */
export interface PenggunaPlatform {
  id: number
  nama: string
  email: string
  status: string
  superadmin_platform: boolean
  usaha: { usaha_id: number; nama: string | null; peran: string; status: string }[]
  terdaftar_pada: number
}

export interface SetelanPendaftaran {
  mode: 'undangan' | 'terbuka'
  email_diizinkan: string[]
}

export interface AnggotaTim {
  user_id: number
  nama: string | null
  email: string | null
  peran: 'owner' | 'admin' | 'staf'
  status: string
}

export interface UndanganTim {
  id: number
  email: string
  peran: string
  kedaluwarsa_pada: number
  jumlah_kirim?: number
  status?: string
}

export interface BarisAudit {
  id: number
  waktu: number
  aktor_email: string | null
  usaha_id: number | null
  aksi: string
  objek_jenis: string | null
  objek_id: number | null
  metadata: Record<string, unknown> | null
}

export interface PermintaanOauth {
  client_id: string
  nama_klien: string
  redirect_uri: string
  cakupan: string[]
}
