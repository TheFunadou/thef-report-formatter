import type { UpdateProgress } from '../../types/updates'

const dateFormatter = new Intl.DateTimeFormat('es-MX', {
  day: '2-digit',
  month: 'short',
  year: 'numeric',
})

const dateTimeFormatter = new Intl.DateTimeFormat('es-MX', {
  day: '2-digit',
  month: 'short',
  year: 'numeric',
  hour: '2-digit',
  minute: '2-digit',
})

export function formatUpdateDate(value?: string): string | null {
  if (!value) return null
  const parsed = new Date(value)
  if (Number.isNaN(parsed.getTime())) return null
  return dateFormatter.format(parsed)
}

export function formatLastChecked(value: string | null): string {
  if (!value) return 'Aún no se ha comprobado'
  const parsed = new Date(value)
  if (Number.isNaN(parsed.getTime())) return 'Aún no se ha comprobado'
  return `Última comprobación: ${dateTimeFormatter.format(parsed)}`
}

export function updateProgressPercent(progress: UpdateProgress | null): number | null {
  if (!progress || !progress.total || progress.total <= 0) return null
  return Math.min(100, Math.max(0, Math.round((progress.downloaded / progress.total) * 100)))
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 MB'
  const megabytes = bytes / (1024 * 1024)
  if (megabytes < 1) return `${Math.max(1, Math.round(megabytes * 1024))} KB`
  return `${megabytes.toFixed(1)} MB`
}

export function formatDownloaded(progress: UpdateProgress): string {
  if (!progress.total) return formatBytes(progress.downloaded)
  return `${formatBytes(progress.downloaded)} de ${formatBytes(progress.total)}`
}
