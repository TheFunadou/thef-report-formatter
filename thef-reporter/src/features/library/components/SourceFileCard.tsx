import React from 'react'
import {
  ArrowUpRight,
  ExternalLink,
  FileSpreadsheet,
  FolderSearch,
  Pencil,
  Trash2,
} from 'lucide-react'
import type { SourceFileItem } from '../../../types/sourceFiles'
import { Badge } from '../../../components/ui/badge'
import { Button } from '../../../components/ui/button'
import { cn } from '../../../lib/utils'
import { formatFileSize, formatLibraryDate } from '../format'

interface SourceFileCardProps {
  file: SourceFileItem
  onOpen: (file: SourceFileItem) => void
  onLoadToHome?: (file: SourceFileItem) => void
  onRelink: (file: SourceFileItem) => void
  onEditAlias: (file: SourceFileItem) => void
  onDelete: (file: SourceFileItem) => void
}

export const SourceFileCard: React.FC<SourceFileCardProps> = ({
  file,
  onOpen,
  onLoadToHome,
  onRelink,
  onEditAlias,
  onDelete,
}) => {
  const title = file.alias?.trim() || file.originalFileName

  return (
    <article
      className={cn(
        'flex min-w-0 flex-col rounded-xl border bg-surface p-4',
        file.isAvailable ? 'border-line' : 'border-amber-200/80'
      )}
    >
      <div className="flex min-w-0 items-start gap-3">
        <span className="flex size-9 shrink-0 items-center justify-center rounded-lg border border-line bg-paper text-ink-600">
          <FileSpreadsheet className="size-4" />
        </span>
        <div className="min-w-0 flex-1">
          <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
            <h3 className="min-w-0 break-words text-[13px] font-semibold leading-5 text-ink-900">
              {title}
            </h3>
            <Badge
              tone={file.isAvailable ? 'signal' : 'warning'}
              dot
              className="shrink-0"
            >
              {file.isAvailable ? 'Disponible' : 'Archivo no encontrado'}
            </Badge>
          </div>
          {file.alias && (
            <p className="mt-0.5 break-words text-[11px] leading-4 text-ink-500">
              Archivo: {file.originalFileName}
            </p>
          )}
        </div>
      </div>

      <p
        className="mt-3 line-clamp-2 break-all font-mono text-[10.5px] leading-4 text-ink-500"
        title={file.sourceRoute}
      >
        {file.sourceRoute}
      </p>

      <div className="mt-2 flex flex-wrap gap-x-3 gap-y-1 text-[10.5px] leading-4 text-ink-500">
        <span className="tnum">{formatFileSize(file.fileSize)}</span>
        <span>Alta: {formatLibraryDate(file.addedAt)}</span>
        {file.lastSeenAt && <span>Última vez: {formatLibraryDate(file.lastSeenAt)}</span>}
      </div>

      <div className="mt-auto flex flex-wrap items-center gap-1.5 border-t border-line pt-3">
        <Button
          variant="secondary"
          size="sm"
          onClick={() => onOpen(file)}
          disabled={!file.isAvailable}
          title={
            file.isAvailable
              ? 'Abrir el CSV con la aplicación del sistema'
              : 'El archivo ya no está disponible'
          }
          aria-label={`Abrir ${file.originalFileName}`}
        >
          <ExternalLink />
          Abrir
        </Button>

        {file.isAvailable && onLoadToHome && (
          <Button
            variant="secondary"
            size="sm"
            onClick={() => onLoadToHome(file)}
            className="border-signal-200 text-signal-700 hover:bg-signal-50"
            aria-label={`Cargar ${file.originalFileName} a Inicio`}
          >
            <ArrowUpRight />
            Cargar a Inicio
          </Button>
        )}

        {!file.isAvailable && (
          <Button
            variant="secondary"
            size="sm"
            onClick={() => onRelink(file)}
            aria-label={`Localizar archivo ${file.originalFileName}`}
          >
            <FolderSearch />
            Localizar archivo
          </Button>
        )}

        <Button
          variant="ghost"
          size="sm"
          onClick={() => onEditAlias(file)}
          aria-label={`Editar alias de ${file.originalFileName}`}
        >
          <Pencil />
          Alias
        </Button>

        <Button
          variant="ghost"
          size="sm"
          onClick={() => onDelete(file)}
          className="text-red-600 hover:bg-red-50 hover:text-red-700"
          aria-label={`Eliminar referencia de ${file.originalFileName}`}
        >
          <Trash2 />
          Eliminar
        </Button>
      </div>
    </article>
  )
}
