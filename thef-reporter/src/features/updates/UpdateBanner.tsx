import React from 'react'
import { CheckCircle2, CloudDownload, RefreshCw, X } from 'lucide-react'
import { useUpdates } from './useUpdates'
import { updateProgressPercent } from './format'
import { Button } from '../../components/ui/button'

interface UpdateBannerProps {
  onOpenUpdates: () => void
}

export const UpdateBanner: React.FC<UpdateBannerProps> = ({ onOpenUpdates }) => {
  const {
    available,
    readyToRestart,
    downloading,
    progress,
    dismissedVersion,
    dismissBanner,
    relaunch,
  } = useUpdates()

  if (!available || dismissedVersion === available.version) return null

  const percent = updateProgressPercent(progress)

  return (
    <div
      className="shrink-0 border-b border-signal-200 bg-signal-50 px-4 py-2.5 sm:px-6 lg:px-7"
      role="status"
      aria-live="polite"
    >
      <div className="mx-auto flex w-full max-w-6xl flex-wrap items-center gap-x-3 gap-y-2">
        <span className="flex size-7 shrink-0 items-center justify-center rounded-md bg-signal-600 text-white">
          {readyToRestart ? (
            <CheckCircle2 className="size-4" />
          ) : (
            <CloudDownload className="size-4" />
          )}
        </span>

        <div className="min-w-0 flex-1">
          <p className="text-[12px] font-semibold leading-4 text-signal-800">
            {readyToRestart
              ? 'Actualización lista para aplicarse'
              : downloading
                ? 'Descargando actualización'
                : `Actualización disponible v${available.version}`}
          </p>
          <p className="truncate text-[11px] leading-4 text-ink-600">
            {readyToRestart
              ? 'Reinicia la aplicación para usar la nueva versión.'
              : downloading
                ? percent !== null
                  ? `Progreso de descarga: ${percent}%. Puedes seguir trabajando.`
                  : 'Preparando la descarga. Puedes seguir trabajando.'
                : 'Hay una versión nueva con mejoras y correcciones.'}
          </p>
        </div>

        {readyToRestart ? (
          <>
            <Button variant="primary" size="sm" onClick={() => void relaunch()}>
              <RefreshCw />
              Reiniciar ahora
            </Button>
            <Button variant="ghost" size="sm" onClick={onOpenUpdates}>
              Ver detalles
            </Button>
          </>
        ) : (
          <Button variant="secondary" size="sm" onClick={onOpenUpdates}>
            {downloading ? 'Ver progreso' : 'Ver actualización'}
          </Button>
        )}

        <button
          type="button"
          onClick={dismissBanner}
          className="flex size-7 shrink-0 items-center justify-center rounded-md text-ink-500 transition-colors hover:bg-signal-100 hover:text-ink-800"
          aria-label="Ocultar aviso de actualización"
          title="Ocultar por ahora"
        >
          <X className="size-4" />
        </button>
      </div>
    </div>
  )
}
