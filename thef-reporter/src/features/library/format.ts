/** Human-readable size for library cards; em dash when it is unknown. */
export function formatFileSize(bytes?: number | null): string {
  if (!bytes) return '—'
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
}

/**
 * Formats metadata timestamps. SQLite stores epoch seconds as
 * `timestamp-<seconds>`; generated reports already use a readable local date.
 */
export function formatLibraryDate(value?: string | null): string {
  if (!value) return '—'

  const epoch = /^timestamp-(\d+)$/.exec(value)
  if (epoch) {
    const date = new Date(Number(epoch[1]) * 1000)
    if (!Number.isNaN(date.getTime())) {
      return new Intl.DateTimeFormat('es-MX', { dateStyle: 'medium' }).format(date)
    }
  }

  return value
}
