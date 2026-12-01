import { describe, expect, it, vi } from 'vitest'
import {
  buildBatchOutputName,
  csvStem,
  outputNameKey,
  runBatchExport,
} from './batch'
import { DEFAULT_CLEANING_RULES, type CleaningRules } from '../../types/cleaning'
import type { SelectedCsvFile } from '../../types/csv'
import type { ExportReportResult } from '../../types/report'

function selectedFile(name: string, path = `C:/Datos/${name}`): SelectedCsvFile {
  return {
    id: `file-${name}`,
    path,
    name,
    size: 1024,
  }
}

function resultFor(name: string): ExportReportResult {
  return {
    filePath: `C:/Reportes/${name}`,
    fileName: name,
    folder: 'C:/Reportes',
    format: 'xlsx',
    totalRecords: 3,
    conversionRecords: 1,
    warnings: [],
    elapsedMs: 12,
  }
}

describe('batch output names', () => {
  it('extracts the CSV stem without directories or extension', () => {
    expect(csvStem('C:/Datos/ventas_enero.CSV')).toBe('ventas_enero')
    expect(csvStem('ventas_enero.csv')).toBe('ventas_enero')
  })

  it('derives a name from the CSV when the base is empty', () => {
    expect(buildBatchOutputName('', 'ventas_enero.csv', new Set())).toBe(
      'ventas_enero.xlsx'
    )
  })

  it('composes a base with the CSV stem', () => {
    expect(buildBatchOutputName('reporte', 'ventas_enero.csv', new Set())).toBe(
      'reporte_ventas_enero.xlsx'
    )
  })

  it('removes a provided .xlsx extension from the base', () => {
    expect(buildBatchOutputName('reporte.xlsx', 'ventas.csv', new Set())).toBe(
      'reporte_ventas.xlsx'
    )
  })

  it('does not repeat the CSV stem when the derived base already contains it', () => {
    expect(
      buildBatchOutputName('reporte_ventas_enero', 'ventas_enero.csv', new Set())
    ).toBe('reporte_ventas_enero.xlsx')
  })

  it('builds pdf names when the pdf format is selected', () => {
    expect(buildBatchOutputName('reporte', 'ventas.csv', new Set(), 'pdf')).toBe(
      'reporte_ventas.pdf'
    )
    expect(buildBatchOutputName('reporte.xlsx', 'ventas.csv', new Set(), 'pdf')).toBe(
      'reporte_ventas.pdf'
    )
  })

  it('sanitizes forbidden characters', () => {
    const name = buildBatchOutputName('reporte:2026', 'ventas?.csv', new Set())
    expect(name).toBe('reporte_2026_ventas_.xlsx')
  })

  it('numbers duplicate names inside the batch, ignoring case', () => {
    const used = new Set([outputNameKey('reporte_ventas.xlsx')])
    expect(buildBatchOutputName('reporte', 'ventas.csv', used)).toBe(
      'reporte_ventas (2).xlsx'
    )

    const usedAgain = new Set([
      outputNameKey('reporte_ventas.xlsx'),
      outputNameKey('reporte_ventas (2).xlsx'),
    ])
    expect(buildBatchOutputName('reporte', 'VENTAS.csv', usedAgain)).toBe(
      'reporte_VENTAS (3).xlsx'
    )
  })
})

describe('runBatchExport', () => {
  const files = [selectedFile('enero.csv'), selectedFile('febrero.csv')]

  it('exports every CSV sequentially with its own rules', async () => {
    const rulesByPath: Record<string, CleaningRules> = {
      'C:/Datos/enero.csv': {
        ...DEFAULT_CLEANING_RULES,
        excludedStatuses: ['nuevo'],
      },
      'C:/Datos/febrero.csv': {
        ...DEFAULT_CLEANING_RULES,
        excludeEmptyRows: true,
      },
    }
    const exportFile = vi.fn(async (input: { path: string; outputName: string }) =>
      resultFor(input.outputName)
    )
    const progress: string[][] = []

    const outcome = await runBatchExport({
      files,
      baseName: 'reporte',
      format: 'xlsx',
      rulesFor: (file) => rulesByPath[file.path],
      exportFile,
      onProgress: (items) => progress.push(items.map((item) => item.status)),
    })

    expect(exportFile).toHaveBeenCalledTimes(2)
    expect(exportFile.mock.calls[0][0]).toMatchObject({
      path: 'C:/Datos/enero.csv',
      outputName: 'reporte_enero.xlsx',
      overwrite: false,
      rules: rulesByPath['C:/Datos/enero.csv'],
    })
    expect(exportFile.mock.calls[1][0]).toMatchObject({
      path: 'C:/Datos/febrero.csv',
      outputName: 'reporte_febrero.xlsx',
      overwrite: false,
      rules: rulesByPath['C:/Datos/febrero.csv'],
    })
    expect(outcome.succeeded).toBe(2)
    expect(outcome.failed).toBe(0)
    expect(progress).toContainEqual(['pending', 'pending'])
    expect(progress).toContainEqual(['processing', 'pending'])
    expect(progress).toContainEqual(['success', 'processing'])
    expect(progress).toContainEqual(['success', 'success'])
  })

  it('retries automatically with the suggested name on collision', async () => {
    const exportFile = vi
      .fn()
      .mockRejectedValueOnce({
        code: 'fileExists',
        message: 'Ya existe',
        suggestedName: 'reporte_enero (1).xlsx',
      })
      .mockResolvedValueOnce(resultFor('reporte_enero (1).xlsx'))

    const outcome = await runBatchExport({
      files: [files[0]],
      baseName: 'reporte',
      format: 'xlsx',
      rulesFor: () => DEFAULT_CLEANING_RULES,
      exportFile,
    })

    expect(exportFile).toHaveBeenCalledTimes(2)
    expect(exportFile.mock.calls[1][0]).toMatchObject({
      outputName: 'reporte_enero (1).xlsx',
      overwrite: false,
    })
    expect(outcome.items[0].status).toBe('success')
    expect(outcome.items[0].outputName).toBe('reporte_enero (1).xlsx')
    expect(outcome.items[0].result?.fileName).toBe('reporte_enero (1).xlsx')
  })

  it('keeps successful results when another file fails', async () => {
    const exportFile = vi.fn(async (input: { path: string; outputName: string }) => {
      if (input.path.endsWith('febrero.csv')) {
        throw { code: 'readFailed', message: 'No se pudo leer el CSV.' }
      }
      return resultFor(input.outputName)
    })

    const outcome = await runBatchExport({
      files,
      baseName: 'reporte',
      format: 'xlsx',
      rulesFor: () => DEFAULT_CLEANING_RULES,
      exportFile,
    })

    expect(outcome.succeeded).toBe(1)
    expect(outcome.failed).toBe(1)
    expect(outcome.items[0].status).toBe('success')
    expect(outcome.items[1].status).toBe('error')
    expect(outcome.items[1].error?.message).toContain('No se pudo leer')
  })

  it('stops after a folder failure and marks the rest as skipped', async () => {
    const exportFile = vi.fn().mockRejectedValue({
      code: 'folderNotWritable',
      message: 'La carpeta no tiene permisos de escritura.',
    })

    const outcome = await runBatchExport({
      files,
      baseName: 'reporte',
      format: 'xlsx',
      rulesFor: () => DEFAULT_CLEANING_RULES,
      exportFile,
    })

    expect(exportFile).toHaveBeenCalledTimes(1)
    expect(outcome.items[0].status).toBe('error')
    expect(outcome.items[1].status).toBe('skipped')
    expect(outcome.failed).toBe(1)
    expect(outcome.skipped).toBe(1)
  })

  it('returns an empty outcome when there are no files', async () => {
    const outcome = await runBatchExport({
      files: [],
      baseName: 'reporte',
      format: 'xlsx',
      rulesFor: () => DEFAULT_CLEANING_RULES,
      exportFile: vi.fn(),
    })

    expect(outcome).toEqual({ items: [], succeeded: 0, failed: 0, skipped: 0 })
  })
})
