import React, { useState } from 'react'
import {
  ArrowRight,
  CheckCircle2,
  FolderTree,
  Loader2,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  AlertTriangle,
  FolderOpen,
} from 'lucide-react'
import { ThemeToggle } from '../../../components/layout/ThemeToggle'
import { Button } from '../../../components/ui/button'
import type { Theme } from '../../../lib/theme'
import { cn } from '../../../lib/utils'

interface OnboardingWelcomeProps {
  suggestedExportPath: string
  isSaving: boolean
  error: string | null
  theme: Theme
  onToggleTheme: () => void
  onQuickSetup: () => void
  onPickQuickFolder: () => void
  onCustomSetup: () => void
}

const SAMPLE_SLICES = [
  { label: 'Compra', value: 45, color: '#22C55E' },
  { label: 'Nuevo', value: 25, color: '#38BDF8' },
  { label: 'Cotizado', value: 18, color: '#F97316' },
  { label: 'Contactado', value: 12, color: '#A855F7' },
]

const PIE_GRADIENT = `conic-gradient(${SAMPLE_SLICES.reduce(
  (stops, slice) => {
    const start = stops.offset
    const end = start + slice.value
    return {
      offset: end,
      stops: [...stops.stops, `${slice.color} ${start}% ${end}%`],
    }
  },
  { offset: 0, stops: [] as string[] }
).stops.join(', ')})`

/**
 * First-run welcome: quick setup with factory values or the guided custom
 * wizard. The report sheet on the right is illustrative and marked as such.
 */
export const OnboardingWelcome: React.FC<OnboardingWelcomeProps> = ({
  suggestedExportPath,
  isSaving,
  error,
  theme,
  onToggleTheme,
  onQuickSetup,
  onPickQuickFolder,
  onCustomSetup,
}) => {
  const [selectedMode, setSelectedMode] = useState<'quick' | 'custom'>('quick')

  const handleContinue = () => {
    if (isSaving) return
    if (selectedMode === 'quick') {
      onQuickSetup()
    } else {
      onCustomSetup()
    }
  }

  return (
    <div className="flex min-h-screen w-full flex-col bg-paper font-sans text-ink-900">
      <header className="flex h-14 shrink-0 items-center justify-between px-4 sm:h-16 sm:px-8 lg:px-10">
        <div className="flex items-center gap-2.5">
          <span className="flex size-8 items-center justify-center rounded-md bg-signal-600 text-white">
            <Sparkles className="size-[18px]" strokeWidth={1.9} />
          </span>
          <span className="text-[13px] font-semibold tracking-[-0.01em]">Reportes CRM</span>
        </div>
        <ThemeToggle theme={theme} onToggle={onToggleTheme} />
      </header>

      <main className="mx-auto grid w-full max-w-6xl flex-1 grid-cols-1 items-center gap-8 px-4 pb-8 pt-2 sm:gap-10 sm:px-8 lg:grid-cols-[1.08fr_0.92fr] lg:gap-14 lg:px-10 lg:py-6 2xl:max-w-7xl">
        <section className="mx-auto w-full max-w-xl lg:mx-0">
          <p className="mb-3 font-mono text-[11px] tracking-[0.06em] text-ink-500">
            Del export del CRM al reporte listo
          </p>
          <h1 className="text-[clamp(1.85rem,3.6vw,3.5rem)] font-semibold leading-[1.02] tracking-[-0.035em] text-ink-900">
            Tu CSV ya tiene los datos. Falta el reporte.
          </h1>
          <p className="mt-4 max-w-[60ch] text-sm leading-6 text-ink-600">
            Convierte un export de tu CRM en un Excel claro, con totales, estatus y seguimiento.
            Todo se procesa en este equipo.
          </p>

          <div className="mt-3.5 flex items-start gap-2 text-[12px] leading-5 text-ink-600">
            <ShieldCheck className="mt-0.5 size-4 shrink-0 text-signal-600" strokeWidth={1.9} />
            <span>Sin cuentas, sin servidores y sin subir tus datos.</span>
          </div>

          <h2 className="mt-7 text-[15px] font-semibold tracking-[-0.01em] text-ink-900">
            ¿Cómo quieres continuar?
          </h2>

          <div
            role="radiogroup"
            aria-label="Tipo de configuración"
            className="mt-3 grid grid-cols-1 gap-2.5 sm:grid-cols-2"
          >
            <button
              type="button"
              role="radio"
              aria-checked={selectedMode === 'quick'}
              onClick={() => setSelectedMode('quick')}
              disabled={isSaving}
              className={cn(
                'animate-rise group relative flex flex-col rounded-xl border p-4 text-left transition-colors',
                selectedMode === 'quick'
                  ? 'border-signal-600 bg-signal-50/45 ring-1 ring-signal-600/20'
                  : 'border-line bg-surface hover:border-line-strong hover:bg-paper/60',
                isSaving && 'cursor-not-allowed opacity-70'
              )}
              style={{ animationDelay: '40ms' }}
            >
              <span className="absolute right-3 top-3 rounded-full border border-signal-200 bg-signal-50 px-2 py-0.5 text-[10px] font-semibold text-signal-700">
                Recomendada
              </span>
              <span
                className={cn(
                  'flex size-9 items-center justify-center rounded-lg',
                  selectedMode === 'quick'
                    ? 'bg-signal-50 text-signal-700'
                    : 'bg-paper text-ink-600'
                )}
              >
                <CheckCircle2 className="size-4" strokeWidth={1.9} />
              </span>
              <span className="mt-3 text-[13.5px] font-semibold leading-tight text-ink-900">
                Configuración rápida
              </span>
              <span className="mt-1.5 text-[11.5px] leading-4 text-ink-600">
                Usa la carpeta de Documentos y los valores de fábrica. Podrás cambiarlos cuando
                quieras.
              </span>
            </button>

            <button
              type="button"
              role="radio"
              aria-checked={selectedMode === 'custom'}
              onClick={() => setSelectedMode('custom')}
              disabled={isSaving}
              className={cn(
                'animate-rise group flex flex-col rounded-xl border p-4 text-left transition-colors',
                selectedMode === 'custom'
                  ? 'border-signal-600 bg-signal-50/45 ring-1 ring-signal-600/20'
                  : 'border-line bg-surface hover:border-line-strong hover:bg-paper/60',
                isSaving && 'cursor-not-allowed opacity-70'
              )}
              style={{ animationDelay: '90ms' }}
            >
              <span
                className={cn(
                  'flex size-9 items-center justify-center rounded-lg',
                  selectedMode === 'custom'
                    ? 'bg-signal-50 text-signal-700'
                    : 'bg-paper text-ink-600'
                )}
              >
                <SlidersHorizontal className="size-4" strokeWidth={1.9} />
              </span>
              <span className="mt-3 text-[13.5px] font-semibold leading-tight text-ink-900">
                Configuración personalizada
              </span>
              <span className="mt-1.5 text-[11.5px] leading-4 text-ink-600">
                Elige la carpeta de salida y ajusta estatus, prioridades, orígenes y medios paso a
                paso.
              </span>
            </button>
          </div>

          <div className="mt-4">
            <Button
              type="button"
              variant="primary"
              size="lg"
              onClick={handleContinue}
              disabled={isSaving}
              className="w-full justify-center sm:w-auto sm:min-w-[200px]"
            >
              {isSaving ? (
                <>
                  <Loader2 className="animate-spin" />
                  Preparando tu espacio…
                </>
              ) : (
                <>
                  Continuar
                  <ArrowRight />
                </>
              )}
            </Button>
          </div>

          <div className="mt-3 flex items-start gap-2 rounded-lg border border-line bg-surface/70 px-3 py-2 text-[11px] leading-4 text-ink-500">
            <FolderTree className="mt-0.5 size-3.5 shrink-0 text-ink-500" />
            <span className="min-w-0">
              Carpeta sugerida:{' '}
              <span className="break-all font-mono text-[10.5px] text-ink-700">
                {suggestedExportPath || 'No disponible en este sistema'}
              </span>
            </span>
          </div>

          {error && (
            <div
              role="alert"
              className="mt-3 rounded-lg border border-red-200 bg-red-50 p-3 text-[11.5px] leading-5 text-red-800"
            >
              <div className="flex items-start gap-2">
                <AlertTriangle className="mt-0.5 size-3.5 shrink-0" />
                <span>{error}</span>
              </div>
              <div className="mt-2 flex flex-wrap items-center gap-2 pl-[22px]">
                <button
                  type="button"
                  onClick={onPickQuickFolder}
                  disabled={isSaving}
                  className="inline-flex items-center gap-1.5 rounded-md border border-red-300 bg-surface px-2.5 py-1.5 text-[11px] font-semibold text-red-800 transition-colors hover:bg-red-100 disabled:opacity-60"
                >
                  <FolderOpen className="size-3.5" />
                  Elegir carpeta
                </button>
                <button
                  type="button"
                  onClick={onCustomSetup}
                  disabled={isSaving}
                  className="rounded-md px-2 py-1.5 text-[11px] font-semibold text-red-800 underline-offset-2 hover:underline disabled:opacity-60"
                >
                  Usar configuración personalizada
                </button>
              </div>
            </div>
          )}
        </section>

        <section
          aria-hidden="true"
          className="relative mx-auto w-full max-w-md select-none lg:mx-0 lg:justify-self-end"
        >
          <div className="absolute inset-x-4 -bottom-2 top-3 rotate-[1.5deg] rounded-xl border border-line bg-surface/50" />
          <div className="animate-rise relative -rotate-[1.5deg] rounded-xl border border-line bg-surface p-6 shadow-[0_28px_70px_-38px_rgb(11_18_22/0.45)]">
            <div className="flex items-center justify-between">
              <p className="font-mono text-[10px] uppercase tracking-[0.14em] text-ink-500">
                Reporte comercial
              </p>
              <span className="size-2 rounded-full bg-signal-500" />
            </div>

            <div className="mt-4 flex items-end justify-between gap-3">
              <div>
                <p className="font-mono text-[10px] text-ink-500">Total de leads</p>
                <p className="tnum text-[28px] font-semibold leading-none tracking-[-0.03em] text-ink-900">
                  248
                </p>
              </div>
              <div className="text-right">
                <p className="font-mono text-[10px] text-ink-500">Ventas realizadas</p>
                <p className="tnum text-sm font-semibold text-signal-700">32 · 12.9%</p>
              </div>
            </div>

            <div className="mt-5 flex items-center gap-5">
              <div
                className="size-24 shrink-0 rounded-full border border-line"
                style={{ background: PIE_GRADIENT }}
              />
              <ul className="min-w-0 flex-1 space-y-1.5">
                {SAMPLE_SLICES.map((slice) => (
                  <li
                    key={slice.label}
                    className="flex items-center justify-between gap-2 font-mono text-[10.5px] text-ink-600"
                  >
                    <span className="flex min-w-0 items-center gap-1.5">
                      <span
                        className="size-2 shrink-0 rounded-sm"
                        style={{ backgroundColor: slice.color }}
                      />
                      <span className="truncate">{slice.label}</span>
                    </span>
                    <span className="tnum text-ink-800">{slice.value}%</span>
                  </li>
                ))}
              </ul>
            </div>

            <div className="mt-5 space-y-1 border-t border-line pt-3">
              {[
                ['Estatus', 'Leads'],
                ['Compra', '32'],
                ['Cotizado', '45'],
                ['Nuevo', '62'],
              ].map(([label, value], index) => (
                <div
                  key={label}
                  className={cn(
                    'flex items-center justify-between gap-3 font-mono text-[10.5px]',
                    index === 0
                      ? 'pb-1 text-[9.5px] uppercase tracking-[0.08em] text-ink-500'
                      : 'text-ink-700'
                  )}
                >
                  <span className="truncate">{label}</span>
                  <span className="tnum">{value}</span>
                </div>
              ))}
            </div>
          </div>
          <p className="mt-4 text-center font-mono text-[10px] text-ink-500">
            Vista ilustrativa de un reporte generado.
          </p>
        </section>
      </main>
    </div>
  )
}
