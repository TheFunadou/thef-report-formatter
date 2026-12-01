import { describe, expect, it } from 'vitest'
import { ensureReportExtension, toExportReportError } from './report'

describe('toExportReportError', () => {
  it('reads the serialized backend error', () => {
    expect(
      toExportReportError({
        code: 'fileExists',
        message: 'Ya existe un archivo.',
        suggestedName: 'reporte (1).xlsx',
      })
    ).toEqual({
      code: 'fileExists',
      message: 'Ya existe un archivo.',
      suggestedName: 'reporte (1).xlsx',
    })
  })

  it('maps legacy prefixed strings', () => {
    expect(toExportReportError('FOLDER_NOT_WRITABLE|Sin permisos')).toEqual({
      code: 'folderNotWritable',
      message: 'Sin permisos',
    })
  })

  it('keeps plain strings as write failures', () => {
    expect(toExportReportError('Falló la escritura')).toEqual({
      code: 'writeFailed',
      message: 'Falló la escritura',
    })
  })

  it('falls back to an actionable message for unknown values', () => {
    const parsed = toExportReportError(null)
    expect(parsed.code).toBe('writeFailed')
    expect(parsed.message).toMatch(/No se pudo generar el reporte/i)
  })
})

describe('ensureReportExtension', () => {
  it('defaults to xlsx when no format is given', () => {
    expect(ensureReportExtension('reporte')).toBe('reporte.xlsx')
  })

  it('adds the pdf extension', () => {
    expect(ensureReportExtension('reporte', 'pdf')).toBe('reporte.pdf')
    expect(ensureReportExtension(' reporte ', 'pdf')).toBe('reporte.pdf')
  })

  it('replaces a stale extension instead of duplicating it', () => {
    expect(ensureReportExtension('reporte.XLSX', 'xlsx')).toBe('reporte.xlsx')
    expect(ensureReportExtension('reporte.pdf', 'xlsx')).toBe('reporte.xlsx')
    expect(ensureReportExtension('reporte.xlsx', 'pdf')).toBe('reporte.pdf')
  })
})
