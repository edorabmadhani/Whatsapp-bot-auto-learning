import { ChevronDown, Star } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import { KotakCentang } from '@/components/ui/kendali'
import type { TempelanUsaha, Usaha } from '@/lib/ultiwa-api'
import { cn } from '@/lib/utils'

/**
 * Pemilih usaha MULTI untuk baris nomor (perintah pemilik 2026-12-05):
 * satu nomor boleh ditempel ke banyak usaha. Pemicu menampilkan
 * ringkasan ringkas (usaha utama + jumlah sisanya); panel berisi
 * daftar centang semua usaha, aksi "Pilih semua"/"Bersihkan", dan
 * bintang untuk menandai usaha utama — persona & suara bot mengikuti
 * usaha utama, pengetahuan digabung dari semua yang ditempel.
 * Perubahan langsung tersimpan per klik (pola PATCH halaman Nomor).
 */
export function PemilihUsahaMulti({
  id,
  usaha,
  terpilih,
  onUbah,
  disabled,
}: {
  id?: string
  usaha: Usaha[]
  terpilih: TempelanUsaha[]
  onUbah: (usahaIds: number[], usahaUtamaId: number | null) => void
  disabled?: boolean
}) {
  const [terbuka, setTerbuka] = useState(false)
  const wadahRef = useRef<HTMLDivElement>(null)

  const ids = terpilih.map((t) => t.id)
  const utama = terpilih.find((t) => t.utama) ?? terpilih[0]
  const ringkasan =
    terpilih.length === 0
      ? null
      : `${utama?.nama ?? '—'}${terpilih.length > 1 ? ` +${terpilih.length - 1} lainnya` : ''}`

  useEffect(() => {
    if (!terbuka) return
    function onPointerDown(e: PointerEvent) {
      if (wadahRef.current && !wadahRef.current.contains(e.target as Node)) setTerbuka(false)
    }
    document.addEventListener('pointerdown', onPointerDown)
    return () => document.removeEventListener('pointerdown', onPointerDown)
  }, [terbuka])

  function toggle(u: Usaha, v: boolean) {
    const baru = v ? [...ids, u.id] : ids.filter((x) => x !== u.id)
    const utamaBaru = utama && baru.includes(utama.id) ? utama.id : (baru[0] ?? null)
    onUbah(baru, utamaBaru)
  }

  function pilihSemua() {
    onUbah(
      usaha.map((u) => u.id),
      utama?.id ?? usaha[0]?.id ?? null,
    )
  }

  function jadikanUtama(u: Usaha) {
    if (ids.includes(u.id)) onUbah(ids, u.id)
  }

  return (
    <div ref={wadahRef} className="relative">
      <button
        type="button"
        id={id}
        disabled={disabled}
        aria-haspopup="dialog"
        aria-expanded={terbuka}
        onClick={() => setTerbuka((b) => !b)}
        className={cn(
          'flex h-10 w-full items-center justify-between gap-2 rounded-control border border-input bg-card px-3 text-sm outline-none transition-[border-color,box-shadow] focus-visible:border-primary focus-visible:ring-2 focus-visible:ring-primary/25 disabled:cursor-not-allowed disabled:opacity-60',
          !ringkasan && 'text-muted-foreground',
          terbuka && 'border-primary ring-2 ring-primary/25',
        )}
      >
        <span className="min-w-0 flex-1 truncate text-left">{ringkasan ?? 'Belum ditempel'}</span>
        <ChevronDown
          className={cn('size-4 shrink-0 text-muted-foreground transition-transform', terbuka && 'rotate-180')}
          aria-hidden
        />
      </button>

      {terbuka ? (
        <div className="absolute inset-x-0 top-full z-50 mt-1.5 min-w-64 overflow-hidden rounded-card border border-border bg-popover text-popover-foreground shadow-raised">
          <div className="flex items-center justify-between gap-2 border-b border-border px-3 py-2">
            <p className="text-xs font-medium text-muted-foreground">
              Tempelkan ke usaha — bintang = usaha utama
            </p>
            <div className="flex shrink-0 items-center gap-1">
              <button
                type="button"
                disabled={disabled}
                onClick={pilihSemua}
                className="rounded-md px-2 py-1 text-xs font-medium text-primary-kuat outline-none transition-colors hover:bg-muted disabled:opacity-50"
              >
                Pilih semua
              </button>
              <button
                type="button"
                disabled={disabled || ids.length === 0}
                onClick={() => onUbah([], null)}
                className="rounded-md px-2 py-1 text-xs font-medium text-muted-foreground outline-none transition-colors hover:bg-muted disabled:opacity-50"
              >
                Bersihkan
              </button>
            </div>
          </div>
          <div className="max-h-64 overflow-y-auto p-1.5">
            {usaha.map((u) => {
              const tercentang = ids.includes(u.id)
              const iniUtama = utama?.id === u.id
              return (
                <div
                  key={u.id}
                  className="flex items-center gap-2.5 rounded-md px-2 py-1.5 transition-colors hover:bg-muted"
                >
                  <KotakCentang
                    id={`${id ?? 'usaha'}-centang-${u.id}`}
                    checked={tercentang}
                    disabled={disabled}
                    onCheckedChange={(v) => toggle(u, v === true)}
                    aria-label={`Tempelkan ke ${u.nama}`}
                  />
                  <label
                    htmlFor={`${id ?? 'usaha'}-centang-${u.id}`}
                    className="min-w-0 flex-1 cursor-pointer truncate text-sm"
                  >
                    {u.nama}
                  </label>
                  {tercentang ? (
                    <button
                      type="button"
                      disabled={disabled}
                      onClick={() => jadikanUtama(u)}
                      aria-label={iniUtama ? `${u.nama} adalah usaha utama` : `Jadikan ${u.nama} usaha utama`}
                      title={iniUtama ? 'Usaha utama' : 'Jadikan usaha utama'}
                      className={cn(
                        'shrink-0 rounded-md p-1 outline-none transition-colors hover:bg-card',
                        iniUtama ? 'text-amber-500' : 'text-muted-foreground/50 hover:text-amber-500',
                      )}
                    >
                      <Star className="size-4" fill={iniUtama ? 'currentColor' : 'none'} aria-hidden />
                    </button>
                  ) : null}
                </div>
              )
            })}
            {usaha.length === 0 ? (
              <p className="px-2 py-3 text-sm text-muted-foreground">Belum ada usaha.</p>
            ) : null}
          </div>
          <p className="border-t border-border px-3 py-2 text-xs text-muted-foreground">
            Pengetahuan digabung dari semua usaha yang ditempel; persona mengikuti usaha utama.
          </p>
        </div>
      ) : null}
    </div>
  )
}
