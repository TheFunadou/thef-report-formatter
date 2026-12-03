import React from 'react'
import {
  ExternalLink,
  FileSpreadsheet,
  FileText,
  FolderOpen,
  Trash2,
} from 'lucide-react'
import type { GeneratedReportItem } from '../../../types/library'
import { Badge } from '../../../components/ui/badge'
import { Button } from '../../../components/ui/button'
import { cn } from '../../../lib/utils'
import { formatFileSize, formatLibraryDate } from '../format'

interface GeneratedReportCardProps {
  report: GeneratedReportItem
  onOpen: (report: GeneratedReportItem) => void
  onReveal: (report: GeneratedReportItem) => void
  onDelete: (report: GeneratedReportItem) => void
}

export const GeneratedReportCard: React.FC<GeneratedReportCardProps> = ({
  report,
  onOpen,
  onReveal,
  onDelete,
}) => {
  const isPdf = report.format === 'pdf'
  const Icon = isPdf ? FileText : FileSpreadsheet

  return (
    <article
      className={cn(
        'flex min-w-0 flex-col rounded-xl border bg-surface p-4',
        report.isAvailable ? 'border-line' : 'border-amber-200/80'
      )}
    >
      <div className="flex min-w-0 items-start gap-3">
        <span className="flex size-9 shrink-0 items-center justify-center rounded-lg border border-line bg-paper text-ink-600">
          <Icon className="size-4" />
        </span>
        <div className="min-w-0 flex-1">
          <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
            <h3 className="min-w-0 break-words text-[13px] font-semibold leading-5 text-ink-900">
              {report.reportFileName}
            </h3>
            <Badge tone={isPdf ? 'danger' : 'signal'} className="shrink-0">
              {isPdf ? 'PDF' : 'Excel'}
            </Badge>
            {!report.isAvailable && (
              <Badge tone="warning" dot className="shrink-0">
                Archivo no encontrado
              </Badge>
            )}
          </div>
          <p className="mt-0.5 break-words text-[11px] leading-4 text-ink-500">
            Fuente: {report.sourceFileName}
          </p>
        </div>
      </div>

      <p
        className="mt-3 line-clamp-2 break-all font-mono text-[10.5px] leading-4 text-ink-500"
        title={report.reportRoute}
      >
        {report.reportRoute}
      </p>

      <div className="mt-2 flex flex-wrap gap-x-3 gap-y-1 text-[10.5px] leading-4 text-ink-500">
        <span>Generado: {formatLibraryDate(report.generatedAt)}</span>
        <span className="tnum">{report.totalRecords} registros</span>
        <span className="tnum">
          {report.conversionRecords}{' '}
          {report.conversionRecords === 1 ? 'venta realizada' : 'ventas realizadas'}
        </span>
        <span className="tnum">{formatFileSize(report.fileSize)}</span>
      </div>

      <div className="mt-auto flex flex-wrap items-center gap-1.5 border-t border-line pt-3">
        <Button
          variant="secondary"
          size="sm"
          onClick={() => onOpen(report)}
          disabled={!report.isAvailable}
          title={
            report.isAvailable
              ? 'Abrir el reporte con la aplicación del sistema'
              : 'El archivo ya no está disponible'
          }
          aria-label={`Abrir reporte ${report.reportFileName}`}
        >
          <ExternalLink />
          Abrir reporte
        </Button>

        <Button
          variant="secondary"
          size="sm"
          onClick={() => onReveal(report)}
          disabled={!report.isAvailable}
          aria-label={`Mostrar ${report.reportFileName} en su carpeta`}
        >
          <FolderOpen />
          Mostrar en carpeta
        </Button>

        <Button
          variant="ghost"
          size="sm"
          onClick={() => onDelete(report)}
          className="text-red-600 hover:bg-red-50 hover:text-red-700"
          aria-label={`Eliminar referencia del reporte ${report.reportFileName}`}
        >
          <Trash2 />
          Eliminar
        </Button>
      </div>
    </article>
  )
}
