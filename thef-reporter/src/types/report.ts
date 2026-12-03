import type { CleaningRules } from './cleaning'
import type { SelectedCsvFile } from './csv'

/**
 * Output format for one export run. Both formats are generated locally; PDF is
 * an executive summary without RAW rows or contact data.
 */
export type ReportFormat = 'xlsx' | 'pdf'

export interface ExportReportInput {
  path: string
  rules: CleaningRules
  delimiter?: string
  outputName: string
  /** Optional report title shown in the workbook/PDF; empty uses the default. */
  reportTitle?: string
  /** Per-export folder for the single-file flow; never persisted. */
  outputFolder?: string
  overwrite: boolean
  format?: ReportFormat
}

export interface ExportReportResult {
  filePath: string
  fileName: string
  folder: string
  format: ReportFormat
  totalRecords: number
  conversionRecords: number
  warnings: string[]
  elapsedMs: number
}

export type ExportReportErrorCode =
  | 'fileExists'
  | 'invalidName'
  | 'invalidTitle'
  | 'folderNotWritable'
  | 'readFailed'
  | 'writeFailed'

export interface ExportReportError {
  code: ExportReportErrorCode
  message: string
  suggestedName?: string
}

export type BatchItemStatus = 'pending' | 'processing' | 'success' | 'error' | 'skipped'

export interface BatchItemState {
  file: SelectedCsvFile
  status: BatchItemStatus
  outputName: string
  result?: ExportReportResult
  error?: ExportReportError
}

const LEGACY_CODE_MAP: Record<string, ExportReportErrorCode> = {
  FILE_EXISTS: 'fileExists',
  INVALID_NAME: 'invalidName',
  INVALID_TITLE: 'invalidTitle',
  FOLDER_NOT_WRITABLE: 'folderNotWritable',
  READ_FAILED: 'readFailed',
  WRITE_FAILED: 'writeFailed',
}

/**
 * Tauri rejects with the serialized `ReportError`; older string errors are
 * still understood so the UI always shows an actionable message.
 */
export function toExportReportError(error: unknown): ExportReportError {
  if (error && typeof error === 'object') {
    const candidate = error as Partial<ExportReportError>
    if (typeof candidate.code === 'string' && typeof candidate.message === 'string') {
      return {
        code: candidate.code as ExportReportErrorCode,
        message: candidate.message,
        suggestedName: candidate.suggestedName,
      }
    }
  }

  if (typeof error === 'string') {
    const [prefix, ...rest] = error.split('|')
    const code = LEGACY_CODE_MAP[prefix]
    if (code) {
      return { code, message: rest.join('|') || error }
    }
    return { code: 'writeFailed', message: error }
  }

  if (error instanceof Error && error.message) {
    return { code: 'writeFailed', message: error.message }
  }

  return {
    code: 'writeFailed',
    message:
      'No se pudo generar el reporte. Revisa la carpeta de exportación e inténtalo de nuevo.',
  }
}

/** Replaces a stale `.xlsx`/`.pdf` suffix or appends the chosen extension. */
export function ensureReportExtension(name: string, format: ReportFormat = 'xlsx'): string {
  const trimmed = name.trim()
  const withoutExtension = trimmed.replace(/\.(xlsx|pdf)$/i, '')
  return `${withoutExtension}.${format}`
}

/** Human label used in buttons, help text and success messages. */
export function reportFormatLabel(format: ReportFormat): string {
  return format === 'pdf' ? 'PDF' : 'Excel'
}
