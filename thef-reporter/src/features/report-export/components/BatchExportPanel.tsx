import React from 'react'
import {
  AlertTriangle,
  CheckCircle2,
  Clock3,
  ExternalLink,
  FileCheck,
  FolderOpen,
  Library,
  Loader2,
  MinusCircle,
} from 'lucide-react'
import type { BatchItemState, BatchItemStatus } from '../../../types/report'
import type { LibraryTab } from '../../../types/library'
import { Button } from '../../../components/ui/button'
import { Badge } from '../../../components/ui/badge'
import { cn } from '../../../lib/utils'

interface BatchExportPanelProps {
  items: BatchItemState[]
  isExporting: boolean
  openerError?: string | null
  onOpenFile: (filePath: string) => void
  onRevealInFolder: (filePath: string) => void
  onOpenSettings: () => void
  onOpenLibrary?: (tab?: LibraryTab) => void
}

const statusLabels: Record<BatchItemStatus, string> = {
  pending: 'En espera',
  processing: 'Procesando',
  success: 'Generado',
  error: 'Error',
  skipped: 'Omitido',
}

function statusTone(status: BatchItemStatus): 'neutral' | 'signal' | 'danger' | 'warning' {
  if (status === 'success') return 'signal'
  if (status === 'error') return 'danger'
  if (status === 'skipped') return 'warning'
  return 'neutral'
}

const StatusIcon: React.FC<{ status: BatchItemStatus }> = ({ status }) => {
  if (status === 'processing') {
    return <Loader2 className="size-3.5 animate-spin text-signal-700" />
  }
  if (status === 'success') {
    return <CheckCircle2 className="size-3.5 text-emerald-700" />
  }
  if (status === 'error') {
    return <AlertTriangle className="size-3.5 text-red-600" />
  }
  if (status === 'skipped') {
    return <MinusCircle className="size-3.5 text-amber-600" />
  }
  return <Clock3 className="size-3.5 text-ink-500" />
}

export const BatchExportPanel: React.FC<BatchExportPanelProps> = ({
  items,
  isExporting,
  openerError,
  onOpenFile,
  onRevealInFolder,
  onOpenSettings,
  onOpenLibrary,
}) => {
  const total = items.length
  const completed = items.filter(
    (item) => item.status === 'success' || item.status === 'error' || item.status === 'skipped'
  ).length
  const succeeded = items.filter((item) => item.status === 'success').length
  const failed = items.filter((item) => item.status === 'error').length
  const skipped = items.filter((item) => item.status === 'skipped').length
  const current = items.find((item) => item.status === 'processing')
  const folderIssue = items.some((item) => item.error?.code === 'folderNotWritable')
  const progress = total === 0 ? 0 : Math.round((completed / total) * 100)

  return (
    <section
      aria-label="Exportación por lote"
      className="overflow-hidden rounded-xl border border-line bg-surface"
    >
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-line px-5 py-3">
        <div className="flex items-center gap-2.5">
          <h3 className="text-[13px] font-semibold text-ink-900">Exportación por lote</h3>
          <Badge tone={isExporting ? 'signal' : failed > 0 ? 'warning' : 'neutral'}>
            {completed} de {total}
          </Badge>
        </div>
        <span className="text-[11px] text-ink-500">Un archivo independiente por CSV</span>
      </div>

      <div className="border-b border-line px-5 py-3">
        <div className="flex items-center justify-between gap-3 text-[11px] text-ink-600">
          <span className="flex min-w-0 items-center gap-2">
            {isExporting && <Loader2 className="size-3.5 shrink-0 animate-spin text-signal-700" />}
            {isExporting && current ? (
              <span className="truncate">
                Procesando {Math.min(completed + 1, total)} de {total}:{' '}
                <span className="font-medium text-ink-800">{current.file.name}</span>
              </span>
            ) : isExporting ? (
              <span>Preparando la exportación…</span>
            ) : (
              <span>
                {succeeded} de {total}{' '}
                {total === 1 ? 'reporte generado' : 'reportes generados'}
                {failed > 0 &&
                  ` · ${failed} con error${failed === 1 ? '' : 'es'}`}
                {skipped > 0 && ` · ${skipped} omitido${skipped === 1 ? '' : 's'}`}
              </span>
            )}
          </span>
          <span className="font-mono">{progress}%</span>
        </div>
        <div
          role="progressbar"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={progress}
          aria-label="Progreso de la exportación por lote"
          className="mt-2 h-1.5 overflow-hidden rounded-full bg-paper"
        >
          <div
            className={cn(
              'h-full rounded-full transition-all duration-300',
              failed > 0 && !isExporting ? 'bg-amber-500' : 'bg-signal-600'
            )}
            style={{ width: `${progress}%` }}
          />
        </div>
      </div>

      <div className="divide-y divide-line">
        {items.map((item) => (
          <div key={item.file.id} className="px-5 py-3">
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div className="flex min-w-0 items-start gap-2.5">
                <span className="mt-0.5 shrink-0">
                  <StatusIcon status={item.status} />
                </span>
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <p className="truncate text-[13px] font-medium text-ink-900">
                      {item.file.name}
                    </p>
                    <Badge tone={statusTone(item.status)}>{statusLabels[item.status]}</Badge>
                  </div>

                  {item.status === 'success' && item.result ? (
                    <>
                      <p className="mt-0.5 truncate text-xs font-medium text-ink-800">
                        {item.result.fileName}
                      </p>
                      <p className="mt-0.5 break-all font-mono text-[10.5px] text-ink-500">
                        {item.result.filePath}
                      </p>
                      <p className="mt-1 text-[11px] text-ink-600">
                        {item.result.totalRecords} registro
                        {item.result.totalRecords === 1 ? '' : 's'} ·{' '}
                        {item.result.conversionRecords} venta
                        {item.result.conversionRecords === 1 ? ' realizada' : 's realizadas'} ·{' '}
                        {item.result.elapsedMs} ms
                      </p>
                      {item.result.warnings.length > 0 && (
                        <p className="mt-1 text-[11px] leading-5 text-amber-800">
                          {item.result.warnings.length} advertencia
                          {item.result.warnings.length === 1 ? '' : 's'} en la hoja Resumen.
                        </p>
                      )}
                    </>
                  ) : item.status === 'pending' ? (
                    <p className="mt-0.5 text-[11px] text-ink-500">
                      Se guardará como {item.outputName}
                    </p>
                  ) : item.error ? (
                    <p
                      className={cn(
                        'mt-1 whitespace-pre-line text-[11px] leading-5',
                        item.status === 'skipped' ? 'text-amber-800' : 'text-red-800'
                      )}
                    >
                      {item.error.message}
                    </p>
                  ) : null}
                </div>
              </div>

              {item.status === 'success' && item.result && (
                <div className="flex flex-wrap items-center gap-1.5">
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => onOpenFile(item.result!.filePath)}
                  >
                    <ExternalLink className="size-3.5" />
                    Abrir archivo
                  </Button>
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => onRevealInFolder(item.result!.filePath)}
                  >
                    <FolderOpen className="size-3.5" />
                    Mostrar en carpeta
                  </Button>
                </div>
              )}
            </div>
          </div>
        ))}
      </div>

      {!isExporting && (
        <div className="space-y-2 border-t border-line bg-paper/40 px-5 py-3 text-[11px] leading-5 text-ink-600">
          <p className="flex items-start gap-2">
            <FileCheck className="mt-0.5 size-3.5 shrink-0 text-signal-600" />
            <span>
              Cada archivo se generó por separado. No se reemplazó ningún archivo existente: los
              nombres repetidos reciben un sufijo numérico y aparecen en el resultado.
            </span>
          </p>
          {folderIssue && (
            <div className="flex flex-wrap items-center gap-2 pt-1">
              <span className="text-amber-800">
                La carpeta de exportación no está disponible o no tiene permisos de escritura.
              </span>
              <Button variant="secondary" size="sm" onClick={onOpenSettings}>
                <FolderOpen className="size-3.5" />
                Abrir Configuración
              </Button>
            </div>
          )}
          {onOpenLibrary && (
            <div className="flex flex-wrap items-center gap-2 pt-1">
              <span>
                Los CSV procesados y los reportes generados se registraron en la
                biblioteca para volver a usarlos.
              </span>
              <Button
                variant="ghost"
                size="sm"
                onClick={() => onOpenLibrary('reports')}
              >
                <Library className="size-3.5" />
                Ver reportes
              </Button>
            </div>
          )}
          {openerError && (
            <p role="alert" className="text-red-700">
              {openerError}
            </p>
          )}
        </div>
      )}
    </section>
  )
}
