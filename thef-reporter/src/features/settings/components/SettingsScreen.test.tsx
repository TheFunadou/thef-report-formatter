import type { ComponentProps } from 'react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { SettingsScreen } from './SettingsScreen'
import { clearMockCommands, registerMockCommand } from '../../../lib/tauri'

const SUGGESTED = 'C:/Users/Ana/Documents'

function createProps(
  overrides: Partial<ComponentProps<typeof SettingsScreen>> = {}
): ComponentProps<typeof SettingsScreen> {
  return {
    exportPath: 'D:/Ventas/Excel',
    suggestedExportPath: SUGGESTED,
    theme: 'light',
    onUpdateTheme: vi.fn(),
    onUpdateExportPath: vi.fn(),
    statuses: [],
    onUpdateStatuses: vi.fn(),
    priorities: [],
    onUpdatePriorities: vi.fn(),
    sources: [],
    onUpdateSources: vi.fn(),
    mediums: [],
    onUpdateMediums: vi.fn(),
    onResetAllDefaults: vi.fn(),
    ...overrides,
  }
}

describe('SettingsScreen folder settings', () => {
  beforeEach(() => {
    clearMockCommands()
  })

  it('shows the active custom folder and the restore action', () => {
    render(<SettingsScreen {...createProps()} />)

    expect(screen.getByText('D:/Ventas/Excel')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /Seleccionar carpeta/i })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /^Restablecer ruta$/ })).toBeInTheDocument()
  })

  it('hides the restore action when the active folder matches the suggested one', () => {
    render(<SettingsScreen {...createProps({ exportPath: `${SUGGESTED}/` })} />)

    expect(screen.queryByRole('button', { name: /^Restablecer ruta$/ })).not.toBeInTheDocument()
  })

  it('keeps the previous selection when the native dialog is cancelled', async () => {
    registerMockCommand('pick_folder_dialog', () => null)
    registerMockCommand('validate_export_folder', () => undefined)

    const props = createProps()
    render(<SettingsScreen {...props} />)

    fireEvent.click(screen.getByRole('button', { name: /Seleccionar carpeta/i }))

    await waitFor(() => {
      expect(screen.getByRole('button', { name: /Seleccionar carpeta/i })).toBeEnabled()
    })
    expect(props.onUpdateExportPath).not.toHaveBeenCalled()
    expect(screen.getByText('D:/Ventas/Excel')).toBeInTheDocument()
  })

  it('validates and applies an alternate folder', async () => {
    registerMockCommand('pick_folder_dialog', () => '/home/ana/Ventas')
    registerMockCommand('validate_export_folder', () => undefined)

    const props = createProps()
    render(<SettingsScreen {...props} />)

    fireEvent.click(screen.getByRole('button', { name: /Seleccionar carpeta/i }))

    await waitFor(() => {
      expect(props.onUpdateExportPath).toHaveBeenCalledWith('/home/ana/Ventas')
    })
  })

  it('restores the suggested folder and reports success', async () => {
    registerMockCommand('validate_export_folder', () => undefined)

    const props = createProps()
    render(<SettingsScreen {...props} />)

    fireEvent.click(screen.getByRole('button', { name: /^Restablecer ruta$/ }))

    await waitFor(() => {
      expect(props.onUpdateExportPath).toHaveBeenCalledWith(SUGGESTED)
    })
    expect(
      screen.getByText('Ruta restablecida a la carpeta predeterminada.')
    ).toBeInTheDocument()
  })

  it('shows the validation error and keeps the current path when reset fails', async () => {
    registerMockCommand('validate_export_folder', () => {
      throw 'Sin permisos de escritura.'
    })

    const props = createProps()
    render(<SettingsScreen {...props} />)

    fireEvent.click(screen.getByRole('button', { name: /^Restablecer ruta$/ }))

    await waitFor(() => {
      expect(screen.getByText('Sin permisos de escritura.')).toBeInTheDocument()
    })
    expect(props.onUpdateExportPath).not.toHaveBeenCalled()
    expect(screen.getByText('D:/Ventas/Excel')).toBeInTheDocument()
  })
})

describe('SettingsScreen appearance', () => {
  beforeEach(() => {
    clearMockCommands()
  })

  it('offers light and dark options and reports the selection', () => {
    const onUpdateTheme = vi.fn()
    render(<SettingsScreen {...createProps({ onUpdateTheme })} />)

    fireEvent.mouseDown(screen.getByRole('tab', { name: /Apariencia/i }))

    const light = screen.getByRole('radio', { name: /^Claro/i })
    const dark = screen.getByRole('radio', { name: /^Oscuro/i })
    expect(light).toHaveAttribute('aria-checked', 'true')
    expect(dark).toHaveAttribute('aria-checked', 'false')

    fireEvent.click(dark)
    expect(onUpdateTheme).toHaveBeenCalledWith('dark')
  })

  it('marks the active dark option and explains that reports stay light', () => {
    render(<SettingsScreen {...createProps({ theme: 'dark' })} />)

    fireEvent.mouseDown(screen.getByRole('tab', { name: /Apariencia/i }))

    expect(screen.getByRole('radio', { name: /^Oscuro/i })).toHaveAttribute(
      'aria-checked',
      'true'
    )
    expect(screen.getByText(/Reportes siempre en claro/i)).toBeInTheDocument()
  })
})
