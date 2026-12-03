import type { SelectedCsvFile } from '../../types/csv'
import type { CleaningRules } from '../../types/cleaning'
import {
  toExportReportError,
  type BatchItemState,
  type ExportReportError,
  type ExportReportInput,
  type ExportReportResult,
  type ReportFormat,
} from '../../types/report'

export interface RunBatchExportOptions {
  files: SelectedCsvFile[]
  baseName: string
  /** Same optional title for every report in the batch. */
  reportTitle?: string
  format: ReportFormat
  rulesFor: (file: SelectedCsvFile) => CleaningRules
  exportFile: (input: ExportReportInput) => Promise<ExportReportResult>
  onProgress?: (items: BatchItemState[]) => void
}

export interface BatchExportOutcome {
  items: BatchItemState[]
  succeeded: number
  failed: number
  skipped: number
}

/** Returns the file name without directories or the `.csv` extension. */
export function csvStem(fileName: string): string {
  const leaf = fileName.split(/[\\/]/).pop() ?? fileName
  return leaf.replace(/\.csv$/i, '').trim()
}

function replaceInvalidFilenameCharacters(value: string): string {
  let sanitized = ''
  for (const character of value) {
    const isControl = (character.codePointAt(0) ?? 0) < 0x20
    sanitized += isControl || '<>:"/\\|?*'.includes(character) ? '_' : character
  }
  return sanitized
}

/**
 * Mirrors the backend's basic filename normalization so the batch can reserve
 * distinct names before it starts writing files.
 */
export function sanitizeBatchBase(value: string): string {
  const withoutExtension = value.trim().replace(/\.(xlsx|pdf)$/i, '')
  const sanitized = replaceInvalidFilenameCharacters(withoutExtension)
    .replace(/\s+/g, ' ')
    .replace(/^[ .]+/, '')
    .replace(/[ .]+$/, '')

  return Array.from(sanitized).slice(0, 100).join('').replace(/[ .]+$/, '')
}

export function outputNameKey(name: string): string {
  return name.trim().normalize('NFC').toLowerCase()
}

/**
 * Builds one output name per CSV and avoids duplicates inside the batch.
 *
 * A user-provided base is composed as `<base>_<csv-stem>.<format>`. When the
 * base already ends with the CSV stem (the derived Individual name), it is
 * used as is, so `reporte_ventas` does not become `reporte_ventas_ventas.xlsx`.
 */
export function buildBatchOutputName(
  baseName: string,
  csvFileName: string,
  usedNames: ReadonlySet<string>,
  format: ReportFormat = 'xlsx'
): string {
  const stem = sanitizeBatchBase(csvStem(csvFileName)) || 'reporte'
  const base = sanitizeBatchBase(baseName)

  let candidate = stem
  if (base) {
    const normalizedBase = outputNameKey(base)
    const normalizedStem = outputNameKey(stem)
    candidate =
      normalizedBase === normalizedStem || normalizedBase.endsWith(`_${normalizedStem}`)
        ? base
        : `${base}_${stem}`
  }

  let name = `${candidate}.${format}`
  let suffix = 2
  while (usedNames.has(outputNameKey(name))) {
    name = `${candidate} (${suffix}).${format}`
    suffix += 1
  }
  return name
}

/**
 * Exports every CSV sequentially. A collision inside the batch is resolved
 * with the backend's suggested name; existing files are never overwritten.
 */
export async function runBatchExport(
  options: RunBatchExportOptions
): Promise<BatchExportOutcome> {
  const files = [...options.files]
  if (files.length === 0) {
    return { items: [], succeeded: 0, failed: 0, skipped: 0 }
  }

  const usedNames = new Set<string>()
  const items: BatchItemState[] = files.map((file) => {
    const outputName = buildBatchOutputName(
      options.baseName,
      file.name,
      usedNames,
      options.format
    )
    usedNames.add(outputNameKey(outputName))
    return { file, status: 'pending', outputName }
  })

  const emit = () => {
    options.onProgress?.(items.map((item) => ({ ...item })))
  }

  emit()

  let folderFailure: ExportReportError | null = null

  for (const item of items) {
    if (folderFailure) {
      item.status = 'skipped'
      item.error = folderFailure
      continue
    }

    item.status = 'processing'
    emit()

    const input: ExportReportInput = {
      path: item.file.path,
      rules: options.rulesFor(item.file),
      outputName: item.outputName,
      reportTitle: options.reportTitle,
      overwrite: false,
      format: options.format,
    }

    try {
      item.result = await options.exportFile(input)
      item.status = 'success'
      item.error = undefined
    } catch (error) {
      const parsed = toExportReportError(error)

      if (parsed.code === 'fileExists' && parsed.suggestedName) {
        const alternative = parsed.suggestedName
        item.outputName = alternative
        usedNames.add(outputNameKey(alternative))

        try {
          item.result = await options.exportFile({
            ...input,
            outputName: alternative,
          })
          item.status = 'success'
          item.error = undefined
        } catch (retryError) {
          const retryParsed = toExportReportError(retryError)
          item.status = 'error'
          item.error = retryParsed
          if (retryParsed.code === 'folderNotWritable') {
            folderFailure = retryParsed
          }
        }
      } else {
        item.status = 'error'
        item.error = parsed
        if (parsed.code === 'folderNotWritable') {
          folderFailure = parsed
        }
      }
    }
  }

  emit()

  const succeeded = items.filter((item) => item.status === 'success').length
  const failed = items.filter((item) => item.status === 'error').length
  const skipped = items.filter((item) => item.status === 'skipped').length

  return { items, succeeded, failed, skipped }
}
