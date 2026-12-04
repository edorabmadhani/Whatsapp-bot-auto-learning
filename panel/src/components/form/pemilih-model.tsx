import { Check, ChevronDown, CornerDownLeft, Search, X } from 'lucide-react'
import { useEffect, useId, useMemo, useRef, useState } from 'react'
import { cn } from '@/lib/utils'

/**
 * Pemilih model AI — combobox kustom pengganti datalist bawaan browser
 * dan daftar chip. Kolom menampilkan model terpilih; klik membukakan
 * panel berisi pencarian (menempel di atas) + daftar opsi yang bisa
 * digulir. Model di luar daftar tetap bisa dipakai: ketik namanya lalu
 * pilih baris "Pakai …" (atau tekan Enter).
 */
export function PemilihModel({
  nilai,
  onUbah,
  pilihan,
  placeholder = 'Pilih atau ketik model…',
  ariaLabel,
  className,
  disabled,
}: {
  nilai: string
  onUbah: (model: string) => void
  pilihan: string[]
  placeholder?: string
  ariaLabel?: string
  className?: string
  disabled?: boolean
}) {
  const [terbuka, setTerbuka] = useState(false)
  const [cari, setCari] = useState('')
  const [aktif, setAktif] = useState(0)
  const wadahRef = useRef<HTMLDivElement>(null)
  const cariRef = useRef<HTMLInputElement>(null)
  const daftarRef = useRef<HTMLDivElement>(null)
  const idDasar = useId().replace(/[^a-zA-Z0-9]/g, '')

  const unik = useMemo(() => [...new Set(pilihan)], [pilihan])
  const kueri = cari.trim()
  const cocok = useMemo(
    () => unik.filter((m) => m.toLowerCase().includes(kueri.toLowerCase())),
    [unik, kueri],
  )
  // Baris "pakai teks ini" muncul bila kueri bukan salah satu opsi persis.
  const adaBuatBaru = kueri !== '' && !unik.some((m) => m.toLowerCase() === kueri.toLowerCase())
  const jumlahBaris = cocok.length + (adaBuatBaru ? 1 : 0)

  function buka() {
    if (disabled) return
    setCari('')
    const idx = unik.indexOf(nilai)
    setAktif(idx >= 0 ? idx : 0)
    setTerbuka(true)
  }

  function tutup() {
    setTerbuka(false)
    setCari('')
  }

  function pilih(model: string) {
    onUbah(model)
    tutup()
  }

  function nilaiBaris(i: number): string {
    return adaBuatBaru && i === 0 ? kueri : cocok[i - (adaBuatBaru ? 1 : 0)]!
  }

  // Tutup saat klik di luar komponen.
  useEffect(() => {
    if (!terbuka) return
    function onPointerDown(e: PointerEvent) {
      if (wadahRef.current && !wadahRef.current.contains(e.target as Node)) {
        setTerbuka(false)
        setCari('')
      }
    }
    document.addEventListener('pointerdown', onPointerDown)
    return () => document.removeEventListener('pointerdown', onPointerDown)
  }, [terbuka])

  // Fokuskan pencarian + pastikan baris aktif terlihat saat panel dibuka.
  useEffect(() => {
    if (terbuka) cariRef.current?.focus()
  }, [terbuka])

  useEffect(() => {
    if (!terbuka) return
    const el = daftarRef.current?.querySelector<HTMLElement>(`[data-baris="${aktif}"]`)
    // jsdom tidak mengimplementasikan scrollIntoView — jaga agar tidak meledak.
    if (el && typeof el.scrollIntoView === 'function') {
      try {
        el.scrollIntoView({ block: 'nearest' })
      } catch {
        /* abaikan */
      }
    }
  }, [aktif, terbuka])

  function onKunciCari(e: React.KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      e.preventDefault()
      setAktif((a) => (jumlahBaris === 0 ? 0 : (a + 1) % jumlahBaris))
    } else if (e.key === 'ArrowUp') {
      e.preventDefault()
      setAktif((a) => (jumlahBaris === 0 ? 0 : (a - 1 + jumlahBaris) % jumlahBaris))
    } else if (e.key === 'Enter') {
      e.preventDefault()
      if (jumlahBaris > 0) pilih(nilaiBaris(Math.min(aktif, jumlahBaris - 1)))
      else if (kueri) pilih(kueri)
    } else if (e.key === 'Escape') {
      e.preventDefault()
      tutup()
    }
  }

  return (
    <div ref={wadahRef} className={cn('relative', className)}>
      <div
        className={cn(
          'flex h-10 w-full items-center rounded-control border border-input bg-card text-sm transition-[border-color,box-shadow]',
          terbuka && 'border-primary ring-2 ring-primary/25',
          disabled && 'cursor-not-allowed opacity-60',
        )}
      >
        <button
          type="button"
          disabled={disabled}
          aria-haspopup="listbox"
          aria-expanded={terbuka}
          aria-label={ariaLabel}
          onClick={() => (terbuka ? tutup() : buka())}
          className="flex h-full min-w-0 flex-1 items-center gap-2 px-3 text-left outline-none"
        >
          <span className={cn('min-w-0 flex-1 truncate', !nilai && 'text-muted-foreground/70')}>
            {nilai || placeholder}
          </span>
          <ChevronDown
            className={cn('size-4 shrink-0 text-muted-foreground transition-transform', terbuka && 'rotate-180')}
            aria-hidden
          />
        </button>
        {nilai && !disabled ? (
          <button
            type="button"
            aria-label="Kosongkan model"
            onClick={() => onUbah('')}
            className="mr-1.5 shrink-0 rounded-md p-1 text-muted-foreground transition-colors hover:bg-muted hover:text-foreground"
          >
            <X className="size-3.5" aria-hidden />
          </button>
        ) : null}
      </div>

      {terbuka ? (
        <div className="absolute inset-x-0 top-full z-50 mt-1.5 overflow-hidden rounded-card border border-border bg-popover text-popover-foreground shadow-raised">
          <div className="flex items-center gap-2 border-b border-border px-3">
            <Search className="size-4 shrink-0 text-muted-foreground" aria-hidden />
            <input
              ref={cariRef}
              value={cari}
              onChange={(e) => {
                setCari(e.target.value)
                setAktif(0)
              }}
              onKeyDown={onKunciCari}
              placeholder="Cari model…"
              aria-label="Cari model"
              aria-activedescendant={jumlahBaris > 0 ? `${idDasar}-baris-${aktif}` : undefined}
              className="h-10 w-full bg-transparent text-sm outline-none placeholder:text-muted-foreground/70"
            />
          </div>
          <div ref={daftarRef} role="listbox" aria-label={ariaLabel ?? 'Daftar model'} className="max-h-[260px] overflow-y-auto p-1">
            {adaBuatBaru ? (
              <button
                type="button"
                role="option"
                id={`${idDasar}-baris-0`}
                data-baris={0}
                aria-selected={nilai === kueri}
                onMouseEnter={() => setAktif(0)}
                onClick={() => pilih(kueri)}
                className={cn(
                  'flex w-full items-center gap-2 rounded-md px-2.5 py-2 text-left text-sm outline-none',
                  aktif === 0 && 'bg-muted',
                )}
              >
                <CornerDownLeft className="size-4 shrink-0 text-muted-foreground" aria-hidden />
                <span className="min-w-0 flex-1 truncate">
                  Pakai “{kueri}”
                </span>
              </button>
            ) : null}
            {cocok.map((m, i) => {
              const baris = i + (adaBuatBaru ? 1 : 0)
              const terpilih = m === nilai
              return (
                <button
                  key={m}
                  type="button"
                  role="option"
                  id={`${idDasar}-baris-${baris}`}
                  data-baris={baris}
                  aria-selected={terpilih}
                  onMouseEnter={() => setAktif(baris)}
                  onClick={() => pilih(m)}
                  className={cn(
                    'flex w-full items-center gap-2 rounded-md px-2.5 py-2 text-left text-sm outline-none',
                    aktif === baris && 'bg-muted',
                  )}
                >
                  <span className="min-w-0 flex-1 truncate">{m}</span>
                  {terpilih ? <Check className="size-4 shrink-0 text-primary-kuat" aria-hidden /> : null}
                </button>
              )
            })}
            {jumlahBaris === 0 ? (
              <p className="px-2.5 py-3 text-sm text-muted-foreground">
                {unik.length === 0
                  ? 'Belum ada model terdeteksi. Ketik nama model untuk memakainya langsung.'
                  : 'Tidak ada model yang cocok dengan pencarian.'}
              </p>
            ) : null}
          </div>
        </div>
      ) : null}
    </div>
  )
}
