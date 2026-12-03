import React from 'react'
import {
  AlertTriangle,
  CalendarClock,
  CheckCircle2,
  CloudDownload,
  ExternalLink,
  Info,
  RefreshCw,
  ShieldCheck,
} from 'lucide-react'
import { useUpdates } from './useUpdates'
import {
  formatDownloaded,
  formatLastChecked,
  formatUpdateDate,
  updateProgressPercent,
} from './format'
import { Button } from '../../components/ui/button'
import { Card } from '../../components/ui/card'
import { Badge } from '../../components/ui/badge'
import { Checkbox } from '../../components/ui/checkbox'
import { cn } from '../../lib/utils'

const statusLabel: Record<string, string> = {
  idle: 'Sin comprobar',
  checking: 'Comprobando',
  available: 'Actualización disponible',
  downloading: 'Descargando',
  ready: 'Lista para reiniciar',
  'up-to-date': 'Al día',
}

const statusTone: Record<string, 'neutral' | 'signal' | 'warning' | 'info'> = {
  idle: 'neutral',
  checking: 'info',
  available: 'signal',
  downloading: 'info',
  ready: 'signal',
  'up-to-date': 'neutral',
}

function statusDescription(
  status: string,
  availableVersion: string | null
): string {
  switch (status) {
    case 'checking':
      return 'Consultando el manifiesto de versiones…'
    case 'available':
      return `La versión ${availableVersion} está disponible para instalar.`
    case 'downloading':
      return 'Descargando el paquete de actualización. Puedes seguir usando la aplicación.'
    case 'ready':
      return 'La actualización está instalada. Reinicia para aplicar los cambios.'
    case 'up-to-date':
      return 'Tienes la versión más reciente publicada.'
    default:
      return 'Busca actualizaciones manualmente o activa la comprobación automática.'
  }
}

export const UpdatesScreen: React.FC = () => {
  const {
    initializing,
    initializationError,
    context,
    autoCheck,
    checking,
    downloading,
    available,
    progress,
    readyToRestart,
    lastCheckedAt,
    error,
    status,
    checkNow,
    installUpdate,
    relaunch,
    setAutoCheck,
    dismissBanner,
    openReleasePage,
    retryInitialization,
  } = useUpdates()

  const percent = updateProgressPercent(progress)
  const releaseDate = formatUpdateDate(available?.date)
  const busy = checking || downloading || initializing
  const canInstall = context?.canAutoInstall === true

  return (
    <div className="space-y-5">
      <div>
        <h2 className="text-[15px] font-semibold tracking-[-0.01em] text-ink-900">
          Versión y actualizaciones
        </h2>
        <p className="mt-0.5 text-xs text-ink-500">
          Comprueba si hay una versión nueva, revisa las notas y actualiza la aplicación.
        </p>
      </div>

      <Card className="max-w-3xl">
        <div className="flex flex-col gap-4 p-5 sm:flex-row sm:items-start sm:justify-between">
          <div className="flex min-w-0 items-start gap-3">
            <span className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-signal-50 text-signal-700">
              <RefreshCw
                className={cn('size-5', checking && 'animate-spin')}
                strokeWidth={1.8}
              />
            </span>
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <h3 className="text-[13px] font-semibold text-ink-900">
                  Aplicación instalada
                </h3>
                <Badge tone={statusTone[status]} dot>
                  {statusLabel[status]}
                </Badge>
                {context?.isDev && <Badge tone="outline">Desarrollo</Badge>}
              </div>
              <p className="mt-1 font-mono text-lg font-semibold tracking-[-0.02em] text-ink-900">
                {context ? `v${context.currentVersion}` : 'v—'}
              </p>
              <p className="mt-0.5 text-[11px] leading-4 text-ink-500">
                {statusDescription(status, available?.version ?? null)}
              </p>
              <p className="mt-1 flex items-center gap-1.5 text-[11px] text-ink-400">
                <CalendarClock className="size-3.5" />
                {formatLastChecked(lastCheckedAt)}
              </p>
            </div>
          </div>

          <div className="flex shrink-0 flex-wrap items-center gap-2 sm:flex-col sm:items-stretch">
            <Button
              variant="primary"
              onClick={() => void checkNow('manual')}
              disabled={busy}
            >
              <RefreshCw className={cn(checking && 'animate-spin')} />
              {checking ? 'Buscando…' : 'Buscar actualizaciones'}
            </Button>
            <Button variant="ghost" size="sm" onClick={() => void openReleasePage()}>
              <ExternalLink />
              Ver historial de versiones
            </Button>
          </div>
        </div>
      </Card>

      {initializationError && (
        <Card className="max-w-3xl border-red-200">
          <div className="flex items-start gap-3 p-5">
            <AlertTriangle className="mt-0.5 size-4 shrink-0 text-red-600" />
            <div className="min-w-0 flex-1">
              <p className="text-[13px] font-semibold text-ink-900">
                No se pudo cargar la información de actualización
              </p>
              <p className="mt-0.5 text-xs leading-5 text-ink-600">
                {initializationError}
              </p>
              <Button
                variant="secondary"
                size="sm"
                className="mt-3"
                onClick={() => void retryInitialization()}
              >
                <RefreshCw />
                Reintentar
              </Button>
            </div>
          </div>
        </Card>
      )}

      {available && (
        <Card className="max-w-3xl border-signal-200">
          <div className="flex items-start gap-3 border-b border-line p-5">
            <span className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-signal-50 text-signal-700">
              <CloudDownload className="size-5" strokeWidth={1.8} />
            </span>
            <div className="min-w-0 flex-1">
              <div className="flex flex-wrap items-center gap-2">
                <h3 className="text-[13px] font-semibold text-ink-900">
                  {readyToRestart
                    ? 'Actualización instalada'
                    : `Nueva versión v${available.version}`}
                </h3>
                {!readyToRestart && <Badge tone="signal">Disponible</Badge>}
                {readyToRestart && <Badge tone="signal">Reinicia para aplicar</Badge>}
              </div>
              <p className="mt-0.5 text-[11px] text-ink-500">
                Versión actual v{available.currentVersion}
                {releaseDate ? ` · Publicada el ${releaseDate}` : ''}
              </p>
            </div>
          </div>

          <div className="space-y-4 p-5">
            {readyToRestart ? (
              <div className="rounded-lg border border-signal-200 bg-signal-50 p-3">
                <div className="flex items-start gap-2">
                  <CheckCircle2 className="mt-0.5 size-4 shrink-0 text-signal-700" />
                  <div>
                    <p className="text-[12px] font-medium text-signal-700">
                      La actualización ya está en tu equipo.
                    </p>
                    <p className="mt-0.5 text-[11px] leading-4 text-ink-600">
                      Reinicia la aplicación para empezar a usar la versión{' '}
                      {available.version}. Si prefieres continuar trabajando, puedes reiniciar
                      más tarde.
                    </p>
                  </div>
                </div>
              </div>
            ) : (
              <>
                {available.body && (
                  <div>
                    <p className="mb-1 text-[11px] font-medium text-ink-700">
                      Notas de la versión
                    </p>
                    <div className="max-h-56 overflow-y-auto rounded-lg border border-line bg-paper/60 p-3">
                      <p className="whitespace-pre-wrap break-words text-[11px] leading-5 text-ink-600">
                        {available.body}
                      </p>
                    </div>
                  </div>
                )}

                {downloading && (
                  <div>
                    <div className="mb-1.5 flex items-center justify-between gap-3 text-[11px]">
                      <span className="font-medium text-ink-700">
                        Descargando actualización…
                      </span>
                      <span className="tnum text-ink-500">
                        {progress
                          ? percent !== null
                            ? `${percent}% · ${formatDownloaded(progress)}`
                            : formatDownloaded(progress)
                          : 'Iniciando…'}
                      </span>
                    </div>
                    <div
                      className="h-2 overflow-hidden rounded-full bg-ink-900/[0.08]"
                      role="progressbar"
                      aria-label="Progreso de descarga de la actualización"
                      aria-valuemin={0}
                      aria-valuemax={100}
                      aria-valuenow={percent ?? undefined}
                      aria-valuetext={
                        percent !== null ? `${percent}% descargado` : 'Descargando'
                      }
                    >
                      <div
                        className={cn(
                          'h-full rounded-full bg-signal-600 transition-[width] duration-200',
                          percent === null && 'w-1/3 animate-pulse'
                        )}
                        style={percent !== null ? { width: `${percent}%` } : undefined}
                      />
                    </div>
                  </div>
                )}

                {canInstall ? (
                  <div className="flex flex-wrap items-center gap-2">
                    <Button
                      variant="primary"
                      onClick={() => void installUpdate()}
                      disabled={downloading}
                    >
                      <CloudDownload />
                      {downloading ? 'Descargando…' : 'Descargar e instalar'}
                    </Button>
                    {context?.platform === 'windows' && (
                      <p className="text-[11px] leading-4 text-ink-500">
                        La aplicación se cerrará y volverá a abrir para instalar la
                        actualización.
                      </p>
                    )}
                  </div>
                ) : (
                  <div className="rounded-lg border border-line bg-paper/60 p-3">
                    <p className="text-[11px] font-medium text-ink-700">
                      Instalación automática no disponible
                    </p>
                    <p className="mt-0.5 text-[11px] leading-4 text-ink-500">
                      {context?.supportMessage ??
                        'Esta instalación no puede reemplazarse a sí misma. Descarga la nueva versión manualmente.'}
                    </p>
                    <Button
                      variant="secondary"
                      size="sm"
                      className="mt-2"
                      onClick={() => void openReleasePage()}
                    >
                      <ExternalLink />
                      Abrir página de descargas
                    </Button>
                  </div>
                )}
              </>
            )}

            {readyToRestart && (
              <div className="flex flex-wrap items-center gap-2">
                <Button variant="primary" onClick={() => void relaunch()}>
                  <RefreshCw />
                  Reiniciar ahora
                </Button>
                <Button variant="ghost" onClick={dismissBanner}>
                  Más tarde
                </Button>
              </div>
            )}
          </div>
        </Card>
      )}

      {error && (
        <Card
          className={cn(
            'max-w-3xl',
            error.background ? 'border-line' : 'border-red-200'
          )}
        >
          <div className="flex items-start gap-3 p-5">
            <AlertTriangle
              className={cn(
                'mt-0.5 size-4 shrink-0',
                error.background ? 'text-amber-600' : 'text-red-600'
              )}
            />
            <div className="min-w-0 flex-1">
              <p className="text-[13px] font-semibold text-ink-900">
                {error.scope === 'download'
                  ? 'No se pudo instalar la actualización'
                  : 'No se pudo comprobar la actualización'}
              </p>
              <p className="mt-0.5 text-xs leading-5 text-ink-600">{error.message}</p>
              {error.detail && (
                <details className="mt-2">
                  <summary className="cursor-pointer text-[11px] font-medium text-ink-500 hover:text-ink-700">
                    Detalle técnico
                  </summary>
                  <p className="mt-1 break-words rounded-md bg-paper p-2 font-mono text-[10px] leading-4 text-ink-500">
                    {error.detail}
                  </p>
                </details>
              )}
              <div className="mt-3 flex flex-wrap gap-2">
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => void checkNow('manual')}
                  disabled={checking || downloading}
                >
                  <RefreshCw />
                  Reintentar
                </Button>
                <Button variant="ghost" size="sm" onClick={() => void openReleasePage()}>
                  <ExternalLink />
                  Abrir página de descargas
                </Button>
              </div>
            </div>
          </div>
        </Card>
      )}

      <Card className="max-w-3xl">
        <div className="p-5">
          <div className="flex items-start gap-3">
            <Info className="mt-0.5 size-4 shrink-0 text-ink-500" />
            <div className="min-w-0 flex-1">
              <h3 className="text-[13px] font-semibold text-ink-900">
                Comprobación automática
              </h3>
              <p className="mt-0.5 text-xs leading-5 text-ink-500">
                Se comprueba al abrir la aplicación y cada 6 horas. Solo se consulta el
                manifiesto de versiones; tus CSV y reportes no se envían.
              </p>
            </div>
          </div>

          <label className="mt-4 flex cursor-pointer items-start gap-3 rounded-lg border border-line bg-paper/60 p-3">
            <Checkbox
              checked={autoCheck}
              onCheckedChange={(checked) => setAutoCheck(checked === true)}
              aria-label="Buscar actualizaciones automáticamente"
              className="mt-0.5"
            />
            <span className="min-w-0">
              <span className="block text-[12px] font-medium text-ink-800">
                Buscar actualizaciones automáticamente
              </span>
              <span className="mt-0.5 block text-[11px] leading-4 text-ink-500">
                Puedes desactivarla y seguir usando “Buscar actualizaciones” cuando quieras.
              </span>
            </span>
          </label>
        </div>
      </Card>

      <Card className="max-w-3xl">
        <div className="flex items-start gap-3 p-5">
          <ShieldCheck className="mt-0.5 size-4 shrink-0 text-signal-600" />
          <div className="min-w-0">
            <h3 className="text-[13px] font-semibold text-ink-900">Privacidad</h3>
            <p className="mt-0.5 text-xs leading-5 text-ink-500">
              La comprobación de actualizaciones es la única función que usa Internet. No se
              envían CSV, reportes, rutas ni datos de contacto. Los paquetes se verifican con
              firma digital antes de instalarse.
            </p>
          </div>
        </div>
      </Card>
    </div>
  )
}
