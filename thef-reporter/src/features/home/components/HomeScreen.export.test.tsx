import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { HomeScreen } from './HomeScreen'
import { clearMockCommands, registerMockCommand } from '../../../lib/tauri'
import type { ExportReportResult } from '../../../types/report'

const initialFile = {
  path: 'C:/Datos/crm_clientes.csv',
  name: 'crm_clientes.csv',
  size: 2048,
}

function reportResult(
  fileName = 'reporte_crm_clientes.xlsx',
  overrides: Partial<ExportReportResult> = {}
): ExportReportResult {
  return {
    filePath: `C:/Reportes/${fileName}`,
    fileName,
    folder: 'C:/Reportes',
    format: 'xlsx',
    totalRecords: 4,
    conversionRecords: 1,
    warnings: [],
    elapsedMs: 42,
    ...overrides,
  }
}

function renderIndividual(onOpenSettings = vi.fn()) {
  render(
    <HomeScreen
      exportPath="C:/Reportes"
      onOpenSettings={onOpenSettings}
      initialFile={initialFile}
    />
  )
  return onOpenSettings
}

describe('HomeScreen Individual export', () => {
  beforeEach(() => {
    clearMockCommands()
  })

  it('shows progress, then the generated report with totals', async () => {
    let resolveExport!: (value: ExportReportResult) => void
    registerMockCommand(
      'export_report',
      () =>
        new Promise<ExportReportResult>((resolve) => {
          resolveExport = resolve
        })
    )

    renderIndividual()
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))

    expect(await screen.findByText(/Generando el reporte…/i)).toBeInTheDocument()
    expect(screen.getByLabelText(/Quitar crm_clientes.csv/i)).toBeDisabled()
    expect(screen.getByLabelText(/Nombre del archivo Excel/i)).toBeDisabled()
    expect(screen.getByLabelText(/Carpeta de esta exportación/i)).toBeDisabled()

    await act(async () => {
      resolveExport(
        reportResult('reporte_crm_clientes.xlsx', {
          warnings: ['No se detectó la columna email.'],
        })
      )
    })

    expect(await screen.findByText('Reporte generado')).toBeInTheDocument()
    expect(screen.getByText('reporte_crm_clientes.xlsx')).toBeInTheDocument()
    expect(screen.getByText(/4 registros incluidos/i)).toBeInTheDocument()
    expect(screen.getByText(/1 venta realizada/i)).toBeInTheDocument()
    expect(screen.getByText(/No se detectó la columna email/i)).toBeInTheDocument()
  })

  it('offers an alternative name when the backend reports a collision', async () => {
    const calls: Array<Record<string, unknown>> = []
    registerMockCommand('export_report', (args: any) => {
      calls.push(args)
      if (calls.length === 1) {
        throw {
          code: 'fileExists',
          message: 'Ya existe un archivo con ese nombre.',
          suggestedName: 'reporte_crm_clientes (1).xlsx',
        }
      }
      return reportResult(String(args.outputName))
    })

    renderIndividual()
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))

    expect(await screen.findByText('El archivo ya existe')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /Usar nombre alternativo/i }))

    await waitFor(() => {
      expect(screen.getByText('reporte_crm_clientes (1).xlsx')).toBeInTheDocument()
    })
    expect(calls).toHaveLength(2)
    expect(calls[0]).toMatchObject({
      outputName: 'reporte_crm_clientes',
      overwrite: false,
    })
    expect(calls[1]).toMatchObject({
      outputName: 'reporte_crm_clientes (1).xlsx',
      overwrite: false,
    })
  })

  it('replaces only after explicit confirmation', async () => {
    const calls: Array<Record<string, unknown>> = []
    registerMockCommand('export_report', (args: any) => {
      calls.push(args)
      if (calls.length === 1) {
        throw {
          code: 'fileExists',
          message: 'Ya existe un archivo con ese nombre.',
          suggestedName: 'reporte_crm_clientes (1).xlsx',
        }
      }
      return reportResult(String(args.outputName))
    })

    renderIndividual()
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))
    await screen.findByText('El archivo ya existe')

    fireEvent.click(screen.getByRole('button', { name: /^Reemplazar$/i }))

    await waitFor(() => {
      expect(screen.getByText('Reporte generado')).toBeInTheDocument()
    })
    expect(calls).toHaveLength(2)
    expect(calls[1]).toMatchObject({
      outputName: 'reporte_crm_clientes',
      overwrite: true,
    })
  })

  it('cancels the overwrite dialog without exporting again', async () => {
    const exportFile = vi.fn().mockRejectedValue({
      code: 'fileExists',
      message: 'Ya existe un archivo con ese nombre.',
      suggestedName: 'reporte_crm_clientes (1).xlsx',
    })
    registerMockCommand('export_report', exportFile)

    renderIndividual()
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))
    await screen.findByText('El archivo ya existe')

    fireEvent.click(screen.getByRole('button', { name: /Cancelar/i }))

    await waitFor(() => {
      expect(screen.queryByText('El archivo ya existe')).not.toBeInTheDocument()
    })
    expect(exportFile).toHaveBeenCalledTimes(1)
    expect(screen.queryByText('Reporte generado')).not.toBeInTheDocument()
  })

  it('shows an actionable folder error and opens Settings', async () => {
    registerMockCommand('export_report', () => {
      throw {
        code: 'folderNotWritable',
        message: 'La carpeta de exportación no tiene permisos de escritura.',
      }
    })
    const onOpenSettings = vi.fn()

    renderIndividual(onOpenSettings)
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))

    expect(
      await screen.findByText(/No se pudo generar el reporte/i)
    ).toBeInTheDocument()
    expect(
      screen.getByText(/La carpeta de exportación no tiene permisos de escritura/i)
    ).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /Abrir Configuración/i }))
    expect(onOpenSettings).toHaveBeenCalledTimes(1)
  })

  it('shows invalid-name and read errors from the backend', async () => {
    registerMockCommand('export_report', () => {
      throw {
        code: 'invalidName',
        message: 'Escribe un nombre para el archivo Excel antes de exportar.',
      }
    })

    renderIndividual()
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))

    expect(
      await screen.findByText(/Escribe un nombre para el archivo Excel/i)
    ).toBeInTheDocument()
    expect(
      screen.queryByRole('button', { name: /Abrir Configuración/i })
    ).not.toBeInTheDocument()
  })

  it('opens the generated file and reveals it in the folder', async () => {
    registerMockCommand('export_report', () => reportResult())
    const openFile = vi.fn()
    const revealFile = vi.fn()
    registerMockCommand('open_report_file', openFile)
    registerMockCommand('reveal_report_in_folder', revealFile)

    renderIndividual()
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))
    await screen.findByText('Reporte generado')

    fireEvent.click(screen.getByRole('button', { name: /Abrir archivo/i }))
    fireEvent.click(screen.getByRole('button', { name: /Mostrar en carpeta/i }))

    await waitFor(() => {
      expect(openFile).toHaveBeenCalledWith({
        path: 'C:/Reportes/reporte_crm_clientes.xlsx',
      })
      expect(revealFile).toHaveBeenCalledWith({
        path: 'C:/Reportes/reporte_crm_clientes.xlsx',
      })
    })
  })

  it('exports a PDF when the PDF format is selected', async () => {
    const calls: Array<Record<string, unknown>> = []
    registerMockCommand('export_report', (args: any) => {
      calls.push(args)
      return reportResult('reporte_crm_clientes.pdf', { format: 'pdf' })
    })

    renderIndividual()
    fireEvent.click(screen.getByRole('radio', { name: /^PDF:/i }))
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))

    expect(await screen.findByText('Reporte generado')).toBeInTheDocument()
    expect(calls[0]).toMatchObject({ format: 'pdf' })
    expect(screen.getByText('reporte_crm_clientes.pdf')).toBeInTheDocument()
  })

  it('previews the output file name and follows the selected format', async () => {
    renderIndividual()

    await waitFor(() => {
      expect(screen.getByLabelText(/Nombre del archivo Excel/i)).toHaveValue(
        'reporte_crm_clientes'
      )
    })
    expect(screen.getByText('reporte_crm_clientes.xlsx')).toBeInTheDocument()

    fireEvent.click(screen.getByRole('radio', { name: /^PDF:/i }))

    expect(screen.getByText('reporte_crm_clientes.pdf')).toBeInTheDocument()
    expect(screen.queryByText('reporte_crm_clientes.xlsx')).not.toBeInTheDocument()
  })

  it('clears a previous result when the output name changes', async () => {
    registerMockCommand('export_report', () => reportResult())

    renderIndividual()
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))
    await screen.findByText('Reporte generado')

    fireEvent.change(screen.getByLabelText(/Nombre del archivo Excel/i), {
      target: { value: 'otro_nombre' },
    })

    expect(screen.queryByText('Reporte generado')).not.toBeInTheDocument()
    expect(screen.getByDisplayValue('otro_nombre')).toBeInTheDocument()
  })

  it('sends the optional report title with the export', async () => {
    const calls: Array<Record<string, unknown>> = []
    registerMockCommand('export_report', (args: any) => {
      calls.push(args)
      return reportResult()
    })

    renderIndividual()
    fireEvent.change(screen.getByLabelText(/Título del reporte/i), {
      target: { value: '  Reporte   de ventas  ' },
    })
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))

    await waitFor(() => expect(calls).toHaveLength(1))
    expect(calls[0]).toMatchObject({ reportTitle: '  Reporte   de ventas  ' })
  })

  it('uses a manual folder for one export without changing the default', async () => {
    const calls: Array<Record<string, unknown>> = []
    registerMockCommand('export_report', (args: any) => {
      calls.push(args)
      return reportResult()
    })

    renderIndividual()

    const folderInput = screen.getByLabelText(/Carpeta de esta exportación/i)
    fireEvent.change(folderInput, { target: { value: '/tmp/reportes-custom' } })
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))

    await waitFor(() => expect(calls).toHaveLength(1))
    expect(calls[0]).toMatchObject({
      outputFolder: '/tmp/reportes-custom',
      overwrite: false,
    })

    expect(screen.getByDisplayValue('/tmp/reportes-custom')).toBeInTheDocument()
    expect(screen.getByText('C:/Reportes')).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /Usar carpeta predeterminada/i }))
    expect(screen.getByDisplayValue('C:/Reportes')).toBeInTheDocument()
  })
})

describe('HomeScreen Multiple export', () => {
  beforeEach(() => {
    clearMockCommands()
  })

  async function renderMultipleFiles() {
    registerMockCommand('pick_csv_files_dialog', () => [
      'C:/Datos/enero.csv',
      'C:/Datos/febrero.csv',
    ])
    registerMockCommand('validate_csv_file', (args: any) => ({
      path: args.path,
      fileName: args.path.split('/').pop(),
      fileSize: 1024,
    }))

    render(<HomeScreen exportPath="C:/Reportes" onOpenSettings={vi.fn()} />)
    fireEvent.click(screen.getByRole('button', { name: /Seleccionar archivos CSV/i }))

    await waitFor(() => {
      expect(screen.getByText('enero.csv')).toBeInTheDocument()
      expect(screen.getByText('febrero.csv')).toBeInTheDocument()
    })
    await waitFor(() => {
      expect(screen.getByLabelText(/Nombre base de los archivos Excel/i)).toHaveValue(
        'reporte'
      )
    })
  }

  it('exports two independent files and reports the batch progress', async () => {
    const calls: Array<Record<string, unknown>> = []
    registerMockCommand('export_report', (args: any) => {
      calls.push(args)
      return reportResult(String(args.outputName))
    })

    await renderMultipleFiles()
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))

    expect(await screen.findByText('Exportación por lote')).toBeInTheDocument()
    await waitFor(() => {
      expect(screen.getByText('2 de 2')).toBeInTheDocument()
    })

    expect(screen.getByText('reporte_enero.xlsx')).toBeInTheDocument()
    expect(screen.getByText('reporte_febrero.xlsx')).toBeInTheDocument()
    expect(calls.map((call) => call.outputName)).toEqual([
      'reporte_enero.xlsx',
      'reporte_febrero.xlsx',
    ])
    expect(calls.every((call) => call.overwrite === false)).toBe(true)
  })

  it('keeps a user-edited base name when more files are added', async () => {
    let pickCount = 0
    registerMockCommand('pick_csv_files_dialog', () => {
      pickCount += 1
      return pickCount === 1 ? ['C:/Datos/enero.csv'] : ['C:/Datos/febrero.csv']
    })
    registerMockCommand('validate_csv_file', (args: any) => ({
      path: args.path,
      fileName: args.path.split('/').pop(),
      fileSize: 1024,
    }))
    const calls: Array<Record<string, unknown>> = []
    registerMockCommand('export_report', (args: any) => {
      calls.push(args)
      return reportResult(String(args.outputName))
    })

    render(<HomeScreen exportPath="C:/Reportes" onOpenSettings={vi.fn()} />)
    fireEvent.click(screen.getByRole('button', { name: /Seleccionar archivos CSV/i }))
    await waitFor(() => expect(screen.getByText('enero.csv')).toBeInTheDocument())

    fireEvent.change(screen.getByLabelText(/Nombre del archivo Excel/i), {
      target: { value: 'mi_lote' },
    })
    fireEvent.click(screen.getByRole('button', { name: /Seleccionar archivos CSV/i }))
    await waitFor(() => expect(screen.getByText('febrero.csv')).toBeInTheDocument())

    expect(screen.getByLabelText(/Nombre base de los archivos Excel/i)).toHaveValue(
      'mi_lote'
    )

    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))
    await waitFor(() => expect(screen.getByText('2 de 2')).toBeInTheDocument())
    expect(calls.map((call) => call.outputName)).toEqual([
      'mi_lote_enero.xlsx',
      'mi_lote_febrero.xlsx',
    ])
  })

  it('derives names from each CSV when the base name is empty', async () => {
    const calls: Array<Record<string, unknown>> = []
    registerMockCommand('export_report', (args: any) => {
      calls.push(args)
      return reportResult(String(args.outputName))
    })

    await renderMultipleFiles()
    fireEvent.change(screen.getByLabelText(/Nombre base de los archivos Excel/i), {
      target: { value: '' },
    })
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))

    await waitFor(() => expect(screen.getByText('2 de 2')).toBeInTheDocument())
    expect(calls.map((call) => call.outputName)).toEqual([
      'enero.xlsx',
      'febrero.xlsx',
    ])
  })

  it('resolves a batch collision with the suggested name', async () => {
    const calls: Array<Record<string, unknown>> = []
    registerMockCommand('export_report', (args: any) => {
      calls.push(args)
      if (calls.length === 1) {
        throw {
          code: 'fileExists',
          message: 'Ya existe un archivo con ese nombre.',
          suggestedName: 'reporte_enero (1).xlsx',
        }
      }
      return reportResult(String(args.outputName))
    })

    await renderMultipleFiles()
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))

    await waitFor(() => {
      expect(screen.getByText('2 de 2')).toBeInTheDocument()
    })
    expect(screen.getByText('reporte_enero (1).xlsx')).toBeInTheDocument()
    expect(calls[1]).toMatchObject({
      outputName: 'reporte_enero (1).xlsx',
      overwrite: false,
    })
  })

  it('keeps successful files when another file fails', async () => {
    registerMockCommand('export_report', (args: any) => {
      if (String(args.path).endsWith('febrero.csv')) {
        throw {
          code: 'readFailed',
          message: 'No se pudo leer el archivo febrero.csv.',
        }
      }
      return reportResult(String(args.outputName))
    })

    await renderMultipleFiles()
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))

    await waitFor(() => {
      expect(screen.getByText(/1 de 2 reportes generados/i)).toBeInTheDocument()
    })
    expect(screen.getByText(/1 con error/i)).toBeInTheDocument()
    expect(screen.getByText('reporte_enero.xlsx')).toBeInTheDocument()
    expect(screen.getByText(/No se pudo leer el archivo febrero.csv/i)).toBeInTheDocument()
  })

  it('stops the batch and offers Settings when the folder is not writable', async () => {
    const exportFile = vi.fn().mockRejectedValue({
      code: 'folderNotWritable',
      message: 'La carpeta de exportación no tiene permisos de escritura.',
    })
    registerMockCommand('export_report', exportFile)
    const onOpenSettings = vi.fn()

    render(<HomeScreen exportPath="C:/Reportes" onOpenSettings={onOpenSettings} />)
    registerMockCommand('pick_csv_files_dialog', () => [
      'C:/Datos/enero.csv',
      'C:/Datos/febrero.csv',
    ])
    registerMockCommand('validate_csv_file', (args: any) => ({
      path: args.path,
      fileName: args.path.split('/').pop(),
      fileSize: 1024,
    }))
    fireEvent.click(screen.getByRole('button', { name: /Seleccionar archivos CSV/i }))
    await waitFor(() => expect(screen.getByText('febrero.csv')).toBeInTheDocument())

    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))

    await waitFor(() => {
      expect(screen.getByText('2 de 2')).toBeInTheDocument()
    })
    expect(exportFile).toHaveBeenCalledTimes(1)
    expect(screen.getByText(/1 omitido/i)).toBeInTheDocument()
    expect(screen.getByText(/La carpeta de exportación no está disponible/i)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /Abrir Configuración/i }))
    expect(onOpenSettings).toHaveBeenCalledTimes(1)
  })

  it('exports one PDF per CSV when the PDF format is selected', async () => {
    const calls: Array<Record<string, unknown>> = []
    registerMockCommand('export_report', (args: any) => {
      calls.push(args)
      return reportResult(String(args.outputName), { format: 'pdf' })
    })

    await renderMultipleFiles()
    fireEvent.click(screen.getByRole('radio', { name: /^PDF:/i }))
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))
    await waitFor(() => expect(screen.getByText('2 de 2')).toBeInTheDocument())

    expect(calls.map((call) => call.outputName)).toEqual([
      'reporte_enero.pdf',
      'reporte_febrero.pdf',
    ])
    expect(calls.every((call) => call.format === 'pdf')).toBe(true)
  })

  it('opens and reveals each generated file from the batch list', async () => {
    registerMockCommand('export_report', (args: any) =>
      reportResult(String(args.outputName))
    )
    const openFile = vi.fn()
    const revealFile = vi.fn()
    registerMockCommand('open_report_file', openFile)
    registerMockCommand('reveal_report_in_folder', revealFile)

    await renderMultipleFiles()
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))
    await waitFor(() => expect(screen.getByText('2 de 2')).toBeInTheDocument())

    const openButtons = screen.getAllByRole('button', { name: /Abrir archivo/i })
    fireEvent.click(openButtons[1])
    fireEvent.click(screen.getAllByRole('button', { name: /Mostrar en carpeta/i })[0])

    expect(openFile).toHaveBeenCalledWith({ path: 'C:/Reportes/reporte_febrero.xlsx' })
    expect(revealFile).toHaveBeenCalledWith({ path: 'C:/Reportes/reporte_enero.xlsx' })
  })

  it('uses the same report title for every batch file', async () => {
    const calls: Array<Record<string, unknown>> = []
    registerMockCommand('export_report', (args: any) => {
      calls.push(args)
      return reportResult(String(args.outputName))
    })

    await renderMultipleFiles()
    fireEvent.change(screen.getByLabelText(/Título del reporte/i), {
      target: { value: 'Reporte mensual' },
    })
    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))
    await waitFor(() => expect(screen.getByText('2 de 2')).toBeInTheDocument())

    expect(calls).toHaveLength(2)
    expect(calls.every((call) => call.reportTitle === 'Reporte mensual')).toBe(true)
  })

  it('uses the default folder for every batch report and does not offer a manual path', async () => {
    const calls: Array<Record<string, unknown>> = []
    registerMockCommand('export_report', (args: any) => {
      calls.push(args)
      return reportResult(String(args.outputName))
    })

    await renderMultipleFiles()

    expect(screen.queryByLabelText(/Carpeta de esta exportación/i)).not.toBeInTheDocument()
    expect(screen.getAllByText('C:/Reportes').length).toBeGreaterThan(0)

    fireEvent.click(screen.getByRole('button', { name: /Procesar y Exportar/i }))
    await waitFor(() => expect(screen.getByText('2 de 2')).toBeInTheDocument())

    expect(calls).toHaveLength(2)
    expect(calls.every((call) => call.outputFolder === undefined)).toBe(true)
  })
})
