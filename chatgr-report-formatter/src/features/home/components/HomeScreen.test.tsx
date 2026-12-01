import { act, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { describe, it, expect, beforeEach, vi } from 'vitest'
import { HomeScreen } from './HomeScreen'
import { registerMockCommand, clearMockCommands } from '../../../lib/tauri'
import type { FileDropEvent } from '../../../lib/tauri'

function registerCsvSelection(paths: string[]) {
  registerMockCommand('pick_csv_files_dialog', () => paths)
  registerMockCommand('validate_csv_file', (args: any) => ({
    path: args.path,
    fileName: String(args.path).split('/').pop(),
    fileSize: 1024,
  }))
}

describe('HomeScreen import flow', () => {
  beforeEach(() => {
    clearMockCommands()
  })

  it('renders the unified dropzone and the default export folder', () => {
    render(<HomeScreen exportPath="C:/Users/Ana/Documents" onOpenSettings={vi.fn()} />)

    expect(screen.getByText(/Arrastra uno o varios archivos CSV aquí/i)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /Seleccionar archivos CSV/i })).toBeInTheDocument()
    expect(screen.getByText('C:/Users/Ana/Documents')).toBeInTheDocument()
    expect(screen.queryByText(/Individual \(Predeterminado\)/i)).not.toBeInTheDocument()
    expect(screen.queryByText(/Múltiple en lote/i)).not.toBeInTheDocument()
  })

  it('selects a valid CSV file via dialog and derives the output name', async () => {
    registerCsvSelection(['C:/Datos/ventas_noviembre.csv'])

    render(<HomeScreen exportPath="C:/Users/Ana/Documents" onOpenSettings={vi.fn()} />)

    fireEvent.click(screen.getByRole('button', { name: /Seleccionar archivos CSV/i }))

    await waitFor(() => {
      expect(screen.getByText('ventas_noviembre.csv')).toBeInTheDocument()
    })

    expect(screen.getByText(/1\.0 KB/i)).toBeInTheDocument()
    expect(screen.getByText(/1 archivo · reporte con detalle completo/i)).toBeInTheDocument()
    await waitFor(() => {
      expect(screen.getByDisplayValue('reporte_ventas_noviembre')).toBeInTheDocument()
    })
    expect(screen.getByRole('button', { name: /Procesar y Exportar/i })).not.toBeDisabled()
  })

  it('processes several files as a batch without asking for a mode', async () => {
    registerCsvSelection(['C:/Datos/leads_1.csv', 'C:/Datos/leads_2.csv'])

    render(<HomeScreen exportPath="C:/Users/Ana/Documents" onOpenSettings={vi.fn()} />)

    fireEvent.click(screen.getByRole('button', { name: /Seleccionar archivos CSV/i }))

    await waitFor(() => {
      expect(screen.getByText('leads_1.csv')).toBeInTheDocument()
      expect(screen.getByText('leads_2.csv')).toBeInTheDocument()
    })

    expect(
      screen.getByText(/2 archivos · un reporte por CSV/i)
    ).toBeInTheDocument()
    await waitFor(() => {
      expect(screen.getByDisplayValue('reporte')).toBeInTheDocument()
    })
    expect(
      screen.queryByText(/Selección múltiple en modo Individual/i)
    ).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: /Procesar y Exportar/i })).not.toBeDisabled()
  })

  it('accepts CSV files dropped through the native Tauri event', async () => {
    let emitDrop: ((event: FileDropEvent) => void) | undefined

    registerMockCommand('subscribe_to_file_drop', ({ onEvent }: any) => {
      emitDrop = onEvent
      return () => {}
    })
    registerMockCommand('validate_csv_file', (args: any) => ({
      path: args.path,
      fileName: 'arrastrado.csv',
      fileSize: 512,
    }))

    render(<HomeScreen exportPath="C:/Users/Ana/Documents" onOpenSettings={vi.fn()} />)

    await waitFor(() => expect(emitDrop).toBeDefined())

    await act(async () => {
      emitDrop?.({ type: 'drop', paths: ['C:/Datos/arrastrado.csv'] })
    })

    await waitFor(() => {
      expect(screen.getByText('arrastrado.csv')).toBeInTheDocument()
    })
  })

  it('ignores dropped files that are not CSV and explains why', async () => {
    let emitDrop: ((event: FileDropEvent) => void) | undefined

    registerMockCommand('subscribe_to_file_drop', ({ onEvent }: any) => {
      emitDrop = onEvent
      return () => {}
    })

    render(<HomeScreen exportPath="C:/Users/Ana/Documents" onOpenSettings={vi.fn()} />)

    await waitFor(() => expect(emitDrop).toBeDefined())

    await act(async () => {
      emitDrop?.({ type: 'drop', paths: ['C:/Datos/notas.txt'] })
    })

    expect(
      await screen.findByText(/Solo se pueden cargar archivos con extensión \.csv/i)
    ).toBeInTheDocument()
  })

  it('removes files individually and allows clearing all', async () => {
    registerCsvSelection(['C:/Datos/archivo_a.csv', 'C:/Datos/archivo_b.csv'])

    render(<HomeScreen exportPath="C:/Users/Ana/Documents" onOpenSettings={vi.fn()} />)

    fireEvent.click(screen.getByRole('button', { name: /Seleccionar archivos CSV/i }))

    await waitFor(() => {
      expect(screen.getByText('archivo_a.csv')).toBeInTheDocument()
      expect(screen.getByText('archivo_b.csv')).toBeInTheDocument()
    })

    fireEvent.click(screen.getAllByTitle('Quitar archivo')[0])

    expect(screen.queryByText('archivo_a.csv')).not.toBeInTheDocument()
    expect(screen.getByText('archivo_b.csv')).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /Quitar todos/i }))
    expect(screen.queryByText('archivo_b.csv')).not.toBeInTheDocument()
  })

  it('configures cleaning rules per file and keeps them in session', async () => {
    registerCsvSelection(['C:/Datos/leads.csv'])
    registerMockCommand('get_csv_preview', () => ({
      path: 'C:/Datos/leads.csv',
      fileName: 'leads.csv',
      delimiter: ',',
      headers: ['nombre', 'estatus'],
      rows: [['Juan', 'nuevo']],
      totalRows: 1,
      warnings: [],
    }))
    registerMockCommand('apply_cleaning_rules', () => ({
      totalRows: 1,
      keptRows: 1,
      excludedTotal: 0,
      excludedByDate: 0,
      excludedByInvalidDate: 0,
      excludedByDuplicates: 0,
      excludedByEmpty: 0,
      excludedByInvalid: 0,
      excludedByStatus: 0,
      invalidDates: 0,
      sampleCleanedRows: [['Juan', 'nuevo']],
      excludedSamples: [],
      warnings: [],
      headers: ['nombre', 'estatus'],
    }))

    render(
      <HomeScreen
        exportPath="C:/Users/Ana/Documents"
        onOpenSettings={vi.fn()}
        statuses={[
          {
            id: 'status-nuevo',
            dimension: 'status',
            matchValue: 'nuevo',
            displayName: 'Nuevo',
            colorHex: '#38BDF8',
            sortOrder: 1,
          },
        ]}
      />
    )

    fireEvent.click(screen.getByRole('button', { name: /Seleccionar archivos CSV/i }))
    await waitFor(() => expect(screen.getByText('leads.csv')).toBeInTheDocument())

    fireEvent.click(screen.getByRole('button', { name: /Reglas de limpieza de leads.csv/i }))
    await waitFor(() => expect(screen.getByText('Reglas de limpieza')).toBeInTheDocument())

    fireEvent.click(screen.getByRole('button', { name: /Usar configuración recomendada/i }))
    fireEvent.click(screen.getByRole('button', { name: /Simular/i }))

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Aplicar reglas/i })).not.toBeDisabled()
    })

    fireEvent.click(screen.getByRole('button', { name: /Aplicar reglas/i }))

    await waitFor(() => {
      expect(screen.getByText(/Limpieza activa en leads.csv/i)).toBeInTheDocument()
    })
  })

  it('consumes the file loaded from the library only once', async () => {
    const onInitialFileConsumed = vi.fn()

    render(
      <HomeScreen
        exportPath="C:/Users/Ana/Documents"
        onOpenSettings={vi.fn()}
        initialFile={{ path: 'C:/Datos/leads.csv', name: 'leads.csv', size: 1024 }}
        onInitialFileConsumed={onInitialFileConsumed}
      />
    )

    await waitFor(() => expect(onInitialFileConsumed).toHaveBeenCalledTimes(1))
    expect(screen.getByText('leads.csv')).toBeInTheDocument()
  })

  it('displays error message when validation fails', async () => {
    registerMockCommand('pick_csv_files_dialog', () => ['C:/Datos/corrupt.csv'])
    registerMockCommand('validate_csv_file', () => {
      throw new Error('El archivo CSV está vacío (0 bytes).')
    })

    render(<HomeScreen exportPath="C:/Users/Ana/Documents" onOpenSettings={vi.fn()} />)

    fireEvent.click(screen.getByRole('button', { name: /Seleccionar archivos CSV/i }))

    await waitFor(() => {
      expect(
        screen.getByText(/El archivo CSV está vacío \(0 bytes\)\./i)
      ).toBeInTheDocument()
    })
  })
})
