import type { LucideIcon } from 'lucide-react'
import { Building2, ChartNoAxesCombined, KeyRound, LayoutDashboard, MessagesSquare, Phone, Puzzle, ReceiptText, ScrollText, Settings, UserCircle } from 'lucide-react'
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
      { judul: 'Dasbor Modern', href: '/', icon: LayoutDashboard, izin: 'dasbor.lihat' },
    ],
  },
  {
    judul: 'ULTIWA',
    item: [
      { judul: 'Percakapan', href: '/percakapan', icon: MessagesSquare, izin: 'dasbor.lihat' },
      { judul: 'Nomor', href: '/nomor', icon: Phone, izin: 'dasbor.lihat' },
      { judul: 'Usaha', href: '/usaha', icon: Building2, izin: 'dasbor.lihat' },
    ],
  },
  {
    judul: 'Halaman',
    item: [
      { judul: 'Profil Saya', href: '/profil', icon: UserCircle, izin: 'profil.lihat' },
      { judul: 'Pengaturan', href: '/pengaturan', icon: Settings, izin: 'pengaturan.lihat' },
      { judul: 'Pusat Laporan', href: '/laporan', icon: ChartNoAxesCombined, izin: 'laporan.lihat' },
      { judul: 'Jejak Audit', href: '/audit', icon: ScrollText, izin: 'audit.lihat' },
      { judul: 'Integrasi', href: '/integrasi', icon: Puzzle, izin: 'pengaturan.lihat' },
      { judul: 'Kunci API', href: '/kunci-api', icon: KeyRound, izin: 'pengaturan.lihat' },
      { judul: 'Tagihan', href: '/tagihan', icon: ReceiptText, izin: 'pengaturan.lihat' },
    ],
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
