import type { ReportFormat } from './report'

/** Tabs shown by the library screen. */
export type LibraryTab = 'sources' | 'reports'

/**
 * One generated XLSX/PDF tracked by SQLite. Only metadata is stored; the file
 * stays in its export folder and `isAvailable` is computed from disk.
 */
export interface GeneratedReportItem {
  id: string
  sourceRoute: string
  sourceFileName: string
  reportRoute: string
  reportFileName: string
  folder: string
  format: ReportFormat
  totalRecords: number
  conversionRecords: number
  generatedAt: string
  fileSize?: number | null
  isAvailable: boolean
}
