import type { LucideIcon } from 'lucide-react'
import { AlertTriangle, BookOpenText, Bot, FileText, Gauge, GraduationCap, Building2, Handshake, KeyRound, LayoutDashboard, MessagesSquare, MessageSquareText, Phone, ScrollText, Settings, ShieldCheck, UserCircle, UserPlus, Users } from 'lucide-react'
import type { Izin } from './peran'

export type ItemMenu = {
  /** Judul yang tampil di sidebar. */
  judul: string
  /** Tujuan navigasi. Kosongkan bila item ini hanya induk. */
  href?: string
  icon?: LucideIcon
  /** Izin minimal untuk melihat item ini. Kosong = terlihat oleh semua yang sudah masuk. */
  izin?: Izin
  /** Label kecil di kanan, mis. "Baru". */
  lencana?: string
  warnaLencana?: 'primary' | 'success' | 'warning' | 'danger' | 'info'
  anak?: ItemMenu[]
  /** Tandai item milik halaman demo — dibuang oleh `pnpm demo:strip`. */
  demo?: boolean
}

export type GrupMenu = {
  judul: string
  item: ItemMenu[]
  demo?: boolean
}

/**
 * SUMBER TUNGGAL menu + breadcrumb + hak akses navigasi.
 * Menambah halaman = tambah satu entri di sini, bukan menyunting Sidebar.
 */
export const MENU: GrupMenu[] = [
  {
    judul: 'Beranda',
    item: [
      { judul: 'Ringkasan', href: '/', icon: LayoutDashboard, izin: 'dasbor.lihat' },
    ],
  },
  {
    judul: 'BotWA',
    item: [
      { judul: 'Percakapan', href: '/percakapan', icon: MessagesSquare, izin: 'dasbor.lihat' },
      { judul: 'Nomor', href: '/nomor', icon: Phone, izin: 'dasbor.lihat' },
      { judul: 'Usaha', href: '/usaha', icon: Building2, izin: 'dasbor.lihat' },
      { judul: 'Bank Jawaban', href: '/bank', icon: BookOpenText, izin: 'dasbor.lihat' },
      { judul: 'Template Pesan', href: '/template', icon: MessageSquareText, izin: 'dasbor.lihat' },
      { judul: 'Latihan & Ujian', href: '/latihan', icon: GraduationCap, izin: 'dasbor.lihat' },
      { judul: 'Grup', href: '/grup', icon: Users, izin: 'dasbor.lihat' },
      { judul: 'Report', href: '/report', icon: FileText, izin: 'dasbor.lihat' },
      { judul: 'Pengaturan AI', href: '/pengaturan-ai', icon: Bot, izin: 'dasbor.lihat' },
      { judul: 'Serah Terima', href: '/serah-terima', icon: Handshake, izin: 'dasbor.lihat' },
      { judul: 'Log Auto-reply', href: '/log-autoreply', icon: ScrollText, izin: 'dasbor.lihat' },
    ],
  },
  {
    judul: 'Langganan',
    item: [
      { judul: 'Paket & Pemakaian', href: '/paket', icon: Gauge, izin: 'paket.lihat' },
      { judul: 'Anggota Tim', href: '/anggota', icon: UserPlus, izin: 'anggota.lihat' },
    ],
  },
  {
    judul: 'Halaman',
    item: [
      { judul: 'Profil Saya', href: '/profil', icon: UserCircle, izin: 'profil.lihat' },
      { judul: 'Pengaturan', href: '/pengaturan', icon: Settings, izin: 'platform.kelola' },
      { judul: 'Kunci API', href: '/kunci-api', icon: KeyRound, izin: 'platform.kelola' },
      { judul: 'Log Error', href: '/log-error', icon: AlertTriangle, izin: 'log.lihat' },
    ],
  },
  {
    judul: 'Platform',
    item: [{ judul: 'Tenant & Langganan', href: '/platform', icon: ShieldCheck, izin: 'platform.kelola' }],
  },
]

/** Daftar rata semua item ber-href — dipakai breadcrumb & pencarian cepat (Cmd+K). */
export const MENU_RATA: Array<{ judul: string; href: string; grup: string; icon?: LucideIcon; izin?: Izin }> =
  MENU.flatMap((grup) =>
    grup.item.flatMap((item) =>
      item.anak
        ? item.anak
            .filter((a): a is ItemMenu & { href: string } => Boolean(a.href))
            .map((a) => ({ judul: `${item.judul} · ${a.judul}`, href: a.href, grup: grup.judul, icon: item.icon, izin: a.izin ?? item.izin }))
        : item.href
          ? [{ judul: item.judul, href: item.href, grup: grup.judul, icon: item.icon, izin: item.izin }]
          : [],
    ),
  )
