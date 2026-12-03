import React from 'react'
import { describe, it, expect, beforeEach, vi } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/react'
import { LibraryScreen } from './LibraryScreen'
import { registerMockCommand, clearMockCommands } from '../../../lib/tauri'
import type { LibraryTab } from '../../../types/library'

const AVAILABLE_SOURCE = {
  id: 'src-1',
  sourceRoute: 'C:/Ventas/crm_activo.csv',
  originalFileName: 'crm_activo.csv',
  alias: 'Leads Noviembre',
  addedAt: '2026-11-20',
  lastSeenAt: '2026-11-21',
  fileSize: 204800,
  isAvailable: true,
}

const MISSING_SOURCE = {
  id: 'src-2',
  sourceRoute: 'C:/Ventas/movido.csv',
  originalFileName: 'movido.csv',
  alias: null,
  addedAt: '2026-11-15',
  fileSize: 10240,
  isAvailable: false,
}

const XLSX_REPORT = {
  id: 'rep-1',
  sourceRoute: 'C:/Ventas/crm_activo.csv',
  sourceFileName: 'crm_activo.csv',
  reportRoute: 'C:/Reportes/reporte_enero.xlsx',
  reportFileName: 'reporte_enero.xlsx',
  folder: 'C:/Reportes',
  format: 'xlsx' as const,
  totalRecords: 120,
  conversionRecords: 25,
  generatedAt: '2026-12-01 10:30',
  fileSize: 4096,
  isAvailable: true,
}

const MISSING_PDF_REPORT = {
  id: 'rep-2',
  sourceRoute: 'C:/Ventas/otro.csv',
  sourceFileName: 'otro.csv',
  reportRoute: 'C:/Reportes/movido.pdf',
  reportFileName: 'movido.pdf',
  folder: 'C:/Reportes',
  format: 'pdf' as const,
  totalRecords: 10,
  conversionRecords: 2,
  generatedAt: '2026-11-28 08:00',
  fileSize: 2048,
  isAvailable: false,
}

function registerLibraryMocks(options?: {
  sources?: unknown[]
  reports?: unknown[]
}) {
  registerMockCommand('list_source_files', () => options?.sources ?? [])
  registerMockCommand('list_generated_reports', () => options?.reports ?? [])
}

function LibraryHarness({ onLoadFileToHome }: {
  onLoadFileToHome?: (file: { path: string; name: string; size: number }) => void
}) {
  const [tab, setTab] = React.useState<LibraryTab>('sources')
  return (
    <LibraryScreen activeTab={tab} onTabChange={setTab} onLoadFileToHome={onLoadFileToHome} />
  )
}

describe('LibraryScreen', () => {
  beforeEach(() => {
    clearMockCommands()
  })

  it('renders source cards with availability and tab counters', async () => {
    registerLibraryMocks({
      sources: [AVAILABLE_SOURCE, MISSING_SOURCE],
      reports: [XLSX_REPORT],
    })

    render(<LibraryScreen activeTab="sources" onTabChange={vi.fn()} />)

    await waitFor(() => {
      expect(screen.getByText('Leads Noviembre')).toBeInTheDocument()
    })

    expect(screen.getByText('Archivo: crm_activo.csv')).toBeInTheDocument()
    expect(screen.getByText('movido.csv')).toBeInTheDocument()
    expect(screen.getByText('Disponible')).toBeInTheDocument()
    expect(screen.getByText('Archivo no encontrado')).toBeInTheDocument()
    expect(
      screen.getByRole('button', { name: /Abrir movido.csv/i })
    ).toBeDisabled()
    expect(
      screen.getByRole('button', { name: /Localizar archivo movido.csv/i })
    ).toBeInTheDocument()

    const sourcesTab = screen.getByRole('tab', { name: /Fuentes CSV/i })
    const reportsTab = screen.getByRole('tab', { name: /Reportes generados/i })
    expect(within(sourcesTab).getByText('2')).toBeInTheDocument()
    expect(within(reportsTab).getByText('1')).toBeInTheDocument()
    expect(screen.getByText('2 de 2 fuentes')).toBeInTheDocument()
  })

  it('opens a source by its library id instead of a raw path', async () => {
    let openedId: string | undefined
    registerLibraryMocks({ sources: [AVAILABLE_SOURCE] })
    registerMockCommand('open_source_file', (args: any) => {
      openedId = args?.id
      return undefined
    })

    render(<LibraryScreen activeTab="sources" onTabChange={vi.fn()} />)

    await waitFor(() => {
      expect(screen.getByText('Leads Noviembre')).toBeInTheDocument()
    })

    fireEvent.click(screen.getByRole('button', { name: /Abrir crm_activo.csv/i }))

    await waitFor(() => {
      expect(openedId).toBe('src-1')
    })
  })

  it('filters source cards by name, alias or route', async () => {
    registerLibraryMocks({ sources: [AVAILABLE_SOURCE, MISSING_SOURCE] })

    render(<LibraryScreen activeTab="sources" onTabChange={vi.fn()} />)

    await waitFor(() => {
      expect(screen.getByText('Leads Noviembre')).toBeInTheDocument()
    })

    fireEvent.change(screen.getByLabelText('Buscar fuentes CSV'), {
      target: { value: 'noviembre' },
    })

    expect(screen.getByText('Leads Noviembre')).toBeInTheDocument()
    expect(screen.queryByText('movido.csv')).not.toBeInTheDocument()
    expect(screen.getByText('1 de 2 fuentes')).toBeInTheDocument()
  })

  it('switches to generated reports, lists them and searches them', async () => {
    registerLibraryMocks({
      sources: [AVAILABLE_SOURCE],
      reports: [XLSX_REPORT, MISSING_PDF_REPORT],
    })

    render(<LibraryHarness />)

    await waitFor(() => {
      expect(screen.getByText('Leads Noviembre')).toBeInTheDocument()
    })

    fireEvent.click(screen.getByRole('tab', { name: /Reportes generados/i }))

    await waitFor(() => {
      expect(screen.getByText('reporte_enero.xlsx')).toBeInTheDocument()
    })

    expect(screen.getByText('Fuente: crm_activo.csv')).toBeInTheDocument()
    expect(screen.getByText('120 registros')).toBeInTheDocument()
    expect(screen.getByText('25 ventas realizadas')).toBeInTheDocument()
    expect(screen.getByText('Excel')).toBeInTheDocument()
    expect(screen.getByText('PDF')).toBeInTheDocument()
    expect(
      screen.getByRole('button', { name: /Abrir reporte movido.pdf/i })
    ).toBeDisabled()

    fireEvent.change(screen.getByLabelText('Buscar reportes generados'), {
      target: { value: 'enero' },
    })

    expect(screen.getByText('reporte_enero.xlsx')).toBeInTheDocument()
    expect(screen.queryByText('movido.pdf')).not.toBeInTheDocument()
    expect(screen.getByText('1 de 2 reportes')).toBeInTheDocument()
  })

  it('opens and reveals a generated report by id', async () => {
    let openedId: string | undefined
    let revealedId: string | undefined
    registerLibraryMocks({ reports: [XLSX_REPORT] })
    registerMockCommand('open_generated_report', (args: any) => {
      openedId = args?.id
      return undefined
    })
    registerMockCommand('reveal_generated_report_in_folder', (args: any) => {
      revealedId = args?.id
      return undefined
    })

    render(<LibraryScreen activeTab="reports" onTabChange={vi.fn()} />)

    await waitFor(() => {
      expect(screen.getByText('reporte_enero.xlsx')).toBeInTheDocument()
    })

    fireEvent.click(screen.getByRole('button', { name: /Abrir reporte reporte_enero.xlsx/i }))
    fireEvent.click(
      screen.getByRole('button', { name: /Mostrar reporte_enero.xlsx en su carpeta/i })
    )

    await waitFor(() => {
      expect(openedId).toBe('rep-1')
      expect(revealedId).toBe('rep-1')
    })
  })

  it('edits an alias from a dialog', async () => {
    let savedAlias: string | undefined
    registerLibraryMocks({ sources: [AVAILABLE_SOURCE] })
    registerMockCommand('update_source_alias', (args: any) => {
      savedAlias = args?.alias
      return undefined
    })

    render(<LibraryScreen activeTab="sources" onTabChange={vi.fn()} />)

    await waitFor(() => {
      expect(screen.getByText('Leads Noviembre')).toBeInTheDocument()
    })

    fireEvent.click(
      screen.getByRole('button', { name: /Editar alias de crm_activo.csv/i })
    )

    const editInput = screen.getByPlaceholderText('Escribe un alias...')
    fireEvent.change(editInput, { target: { value: 'Nuevo Alias VIP' } })
    fireEvent.click(screen.getByRole('button', { name: 'Guardar' }))

    await waitFor(() => {
      expect(savedAlias).toBe('Nuevo Alias VIP')
    })
  })

  it('relinks an unavailable source', async () => {
    let relinkedNewRoute: string | undefined
    registerLibraryMocks({ sources: [MISSING_SOURCE] })
    registerMockCommand('pick_csv_files_dialog', () => [
      'D:/NuevaUbicacion/encontrado.csv',
    ])
    registerMockCommand('validate_csv_file', (args: any) => ({
      path: args.path,
      fileName: 'encontrado.csv',
      fileSize: 1024,
    }))
    registerMockCommand('relink_source_file', (args: any) => {
      relinkedNewRoute = args?.newRoute
      return undefined
    })

    render(<LibraryScreen activeTab="sources" onTabChange={vi.fn()} />)

    await waitFor(() => {
      expect(screen.getByText('Archivo no encontrado')).toBeInTheDocument()
    })

    fireEvent.click(
      screen.getByRole('button', { name: /Localizar archivo movido.csv/i })
    )

    await waitFor(() => {
      expect(relinkedNewRoute).toBe('D:/NuevaUbicacion/encontrado.csv')
    })
  })

  it('loads a source directly into Home', async () => {
    const handleLoadToHome = vi.fn()
    registerLibraryMocks({ sources: [AVAILABLE_SOURCE] })

    render(
      <LibraryScreen
        activeTab="sources"
        onTabChange={vi.fn()}
        onLoadFileToHome={handleLoadToHome}
      />
    )

    await waitFor(() => {
      expect(screen.getByText('Leads Noviembre')).toBeInTheDocument()
    })

    fireEvent.click(
      screen.getByRole('button', { name: /Cargar crm_activo.csv a Inicio/i })
    )

    expect(handleLoadToHome).toHaveBeenCalledWith({
      path: 'C:/Ventas/crm_activo.csv',
      name: 'crm_activo.csv',
      size: 204800,
    })
  })

  it('deletes a report reference after confirmation and keeps the file', async () => {
    let deletedId: string | undefined
    registerLibraryMocks({ reports: [XLSX_REPORT] })
    registerMockCommand('delete_generated_report', (args: any) => {
      deletedId = args?.id
      return undefined
    })

    render(<LibraryScreen activeTab="reports" onTabChange={vi.fn()} />)

    await waitFor(() => {
      expect(screen.getByText('reporte_enero.xlsx')).toBeInTheDocument()
    })

    fireEvent.click(
      screen.getByRole('button', {
        name: /Eliminar referencia del reporte reporte_enero.xlsx/i,
      })
    )

    fireEvent.click(screen.getByRole('button', { name: 'Eliminar referencia' }))

    await waitFor(() => {
      expect(deletedId).toBe('rep-1')
    })
    expect(
      screen.getByText('Referencia eliminada. El reporte generado sigue en el disco.')
    ).toBeInTheDocument()
  })

  it('cleans missing reports without deleting files', async () => {
    let cleaned = false
    registerLibraryMocks({ reports: [MISSING_PDF_REPORT] })
    registerMockCommand('clean_missing_generated_reports', () => {
      cleaned = true
      return 1
    })

    render(<LibraryScreen activeTab="reports" onTabChange={vi.fn()} />)

    await waitFor(() => {
      expect(screen.getByText('movido.pdf')).toBeInTheDocument()
    })

    fireEvent.click(screen.getByRole('button', { name: /Limpiar no encontrados/i }))
    fireEvent.click(screen.getByRole('button', { name: 'Limpiar referencias' }))

    await waitFor(() => {
      expect(cleaned).toBe(true)
    })
    expect(
      screen.getByText(
        '1 referencia(s) eliminada(s). Los archivos en disco no se modificaron.'
      )
    ).toBeInTheDocument()
  })

  it('shows actionable feedback when opening a report fails', async () => {
    registerLibraryMocks({ reports: [XLSX_REPORT] })
    registerMockCommand('open_generated_report', () => {
      throw 'El archivo ya no está disponible. Puede que se haya movido o eliminado.'
    })

    render(<LibraryScreen activeTab="reports" onTabChange={vi.fn()} />)

    await waitFor(() => {
      expect(screen.getByText('reporte_enero.xlsx')).toBeInTheDocument()
    })

    fireEvent.click(
      screen.getByRole('button', { name: /Abrir reporte reporte_enero.xlsx/i })
    )

    await waitFor(() => {
      expect(
        screen.getByText(
          'El archivo ya no está disponible. Puede que se haya movido o eliminado.'
        )
      ).toBeInTheDocument()
    })
  })
})
