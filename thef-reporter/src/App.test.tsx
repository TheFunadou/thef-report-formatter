import { describe, it, expect, beforeEach } from 'vitest'
import { render, screen, fireEvent, waitFor, within } from '@testing-library/react'
import App from './App'
import { registerMockCommand, clearMockCommands } from './lib/tauri'
import {
  DEFAULT_STATUS_CATEGORIES,
  DEFAULT_PRIORITY_CATEGORIES,
  DEFAULT_SOURCE_CATEGORIES,
  DEFAULT_MEDIUM_CATEGORIES,
} from './constants/defaultDimensions'

function registerOnboardingMocks(options: {
  exportPath?: string
  suggested?: string
  onSaveSettings?: (settings: any) => void
  onSaveCategories?: (args: any) => void
  failCategories?: boolean
}) {
  registerMockCommand('get_app_settings', () => ({
    defaultExportPath: options.exportPath ?? 'C:/Users/Ana/Documents',
    onboardingCompleted: false,
    theme: 'light',
  }))
  registerMockCommand(
    'get_suggested_export_folder',
    () => options.suggested ?? 'C:/Users/Ana/Documents'
  )
  registerMockCommand('get_dimension_categories', () => [
    ...DEFAULT_STATUS_CATEGORIES,
    ...DEFAULT_PRIORITY_CATEGORIES,
    ...DEFAULT_SOURCE_CATEGORIES,
    ...DEFAULT_MEDIUM_CATEGORIES,
  ])
  registerMockCommand('validate_export_folder', () => undefined)
  registerMockCommand('save_app_settings', (args: any) => {
    options.onSaveSettings?.(args?.settings)
    return undefined
  })
  registerMockCommand('save_dimension_categories', (args: any) => {
    if (options.failCategories) throw new Error('No se pudo guardar la categoría.')
    options.onSaveCategories?.(args)
    return undefined
  })
}

describe('App Flow & Persistence', () => {
  beforeEach(() => {
    clearMockCommands()
    window.localStorage.clear()
  })

  it('starts on the welcome screen and completes quick setup with factory values', async () => {
    let savedSettings: any = null
    const savedCategories: any[] = []
    registerOnboardingMocks({
      onSaveSettings: (settings) => {
        savedSettings = settings
      },
      onSaveCategories: (args) => savedCategories.push(args),
    })

    render(<App />)

    expect(await screen.findByText(/¿Cómo quieres continuar\?/i)).toBeInTheDocument()
    expect(screen.queryByText(/Asistente de Configuración Inicial/i)).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('radio', { name: /Configuración rápida/i }))
    fireEvent.click(screen.getByRole('button', { name: /Continuar/i }))

    await waitFor(() => {
      expect(screen.getByText('Importación y Procesamiento')).toBeInTheDocument()
    })

    expect(savedSettings).toEqual({
      defaultExportPath: 'C:/Users/Ana/Documents',
      onboardingCompleted: true,
      theme: 'light',
    })
    expect(savedCategories.length).toBe(4)
  })

  it('keeps the user on the welcome screen when persistence fails', async () => {
    registerOnboardingMocks({ failCategories: true })

    render(<App />)
    expect(await screen.findByText(/¿Cómo quieres continuar\?/i)).toBeInTheDocument()

    fireEvent.click(screen.getByRole('radio', { name: /Configuración rápida/i }))
    fireEvent.click(screen.getByRole('button', { name: /Continuar/i }))

    expect(await screen.findByText(/No se pudo guardar la categoría/i)).toBeInTheDocument()
    expect(screen.getByText(/¿Cómo quieres continuar\?/i)).toBeInTheDocument()
    expect(screen.queryByText('Importación y Procesamiento')).not.toBeInTheDocument()
  })

  it('opens the custom wizard from the welcome screen', async () => {
    registerOnboardingMocks({})

    render(<App />)
    expect(await screen.findByText(/¿Cómo quieres continuar\?/i)).toBeInTheDocument()

    fireEvent.click(screen.getByRole('radio', { name: /Configuración personalizada/i }))
    fireEvent.click(screen.getByRole('button', { name: /Continuar/i }))

    expect(await screen.findByText(/Paso 1 de 6/i)).toBeInTheDocument()
    expect(screen.getByText(/Define tu carpeta de exportación predeterminada/i)).toBeInTheDocument()
  })

  it('loads directly into Home when onboarding was previously completed', async () => {
    registerMockCommand('get_app_settings', () => ({
      defaultExportPath: 'D:/Ventas/Excel',
      onboardingCompleted: true,
      theme: 'light',
    }))
    registerMockCommand(
      'get_suggested_export_folder',
      () => 'C:/Users/Ana/Documents'
    )
    registerMockCommand('get_dimension_categories', () => [...DEFAULT_STATUS_CATEGORIES])
    registerMockCommand('list_source_files', () => [])

    render(<App />)

    await waitFor(() => {
      expect(screen.getByText('Importación y Procesamiento')).toBeInTheDocument()
    })

    expect(screen.queryByText(/Asistente de Configuración Inicial/i)).not.toBeInTheDocument()
    expect(screen.getAllByText('D:/Ventas/Excel').length).toBeGreaterThan(0)
  })

  it('uses the cross-platform suggested folder instead of a hardcoded path', async () => {
    registerMockCommand('get_app_settings', () => ({
      defaultExportPath: '',
      onboardingCompleted: true,
      theme: 'light',
    }))
    registerMockCommand('get_suggested_export_folder', () => '/home/ana/Documentos')
    registerMockCommand('get_dimension_categories', () => [...DEFAULT_STATUS_CATEGORIES])
    registerMockCommand('list_source_files', () => [])

    render(<App />)

    await waitFor(() => {
      expect(screen.getAllByText('/home/ana/Documentos').length).toBeGreaterThan(0)
    })
    expect(screen.queryByText('C:/Reportes_CRM')).not.toBeInTheDocument()
  })

  it('applies the stored dark theme on startup', async () => {
    registerMockCommand('get_app_settings', () => ({
      defaultExportPath: 'D:/Ventas/Excel',
      onboardingCompleted: true,
      theme: 'dark',
    }))
    registerMockCommand('get_suggested_export_folder', () => '/home/ana/Documentos')
    registerMockCommand('get_dimension_categories', () => [...DEFAULT_STATUS_CATEGORIES])
    registerMockCommand('list_source_files', () => [])

    render(<App />)

    await waitFor(() => {
      expect(screen.getByText('Importación y Procesamiento')).toBeInTheDocument()
    })
    expect(document.documentElement.dataset.theme).toBe('dark')
    expect(document.documentElement.style.colorScheme).toBe('dark')
  })

  it('toggles the theme from the sidebar and persists it', async () => {
    let savedSettings: any = null
    registerMockCommand('get_app_settings', () => ({
      defaultExportPath: 'D:/Ventas/Excel',
      onboardingCompleted: true,
      theme: 'light',
    }))
    registerMockCommand('get_suggested_export_folder', () => '/home/ana/Documentos')
    registerMockCommand('get_dimension_categories', () => [...DEFAULT_STATUS_CATEGORIES])
    registerMockCommand('list_source_files', () => [])
    registerMockCommand('save_app_settings', (args: any) => {
      savedSettings = args?.settings
      return undefined
    })

    render(<App />)
    await waitFor(() => {
      expect(screen.getByText('Importación y Procesamiento')).toBeInTheDocument()
    })

    fireEvent.click(screen.getByRole('button', { name: /Cambiar a modo oscuro/i }))

    expect(document.documentElement.dataset.theme).toBe('dark')
    await waitFor(() => {
      expect(savedSettings).toEqual({
        defaultExportPath: 'D:/Ventas/Excel',
        onboardingCompleted: true,
        theme: 'dark',
      })
    })
    expect(screen.getByRole('button', { name: /Cambiar a modo claro/i })).toBeInTheDocument()
  })

  it('allows navigating between sections and updating folder in settings', async () => {
    registerMockCommand('get_app_settings', () => ({
      defaultExportPath: 'D:/Ventas/Excel',
      onboardingCompleted: true,
      theme: 'light',
    }))
    registerMockCommand(
      'get_suggested_export_folder',
      () => 'C:/Users/Ana/Documents'
    )
    registerMockCommand('get_dimension_categories', () => [...DEFAULT_STATUS_CATEGORIES])
    registerMockCommand('list_source_files', () => [])
    registerMockCommand('list_generated_reports', () => [])

    render(<App />)

    await waitFor(() => {
      expect(screen.getByText('Importación y Procesamiento')).toBeInTheDocument()
    })

    const sidebar = screen.getByRole('complementary', { name: /Navegación principal/i })

    fireEvent.click(within(sidebar).getByRole('button', { name: /Configuración/i }))
    expect(screen.getByText('Configuración de Preferencias')).toBeInTheDocument()

    fireEvent.click(within(sidebar).getByRole('button', { name: /Biblioteca/i }))
    expect(screen.getByRole('heading', { name: 'Biblioteca' })).toBeInTheDocument()
    expect(screen.getByRole('tab', { name: /Fuentes CSV/i })).toBeInTheDocument()
    expect(screen.getByRole('tab', { name: /Reportes generados/i })).toBeInTheDocument()
  })

  it('updates the theme from the Apariencia settings section', async () => {
    let savedSettings: any = null
    registerMockCommand('get_app_settings', () => ({
      defaultExportPath: 'D:/Ventas/Excel',
      onboardingCompleted: true,
      theme: 'light',
    }))
    registerMockCommand(
      'get_suggested_export_folder',
      () => 'C:/Users/Ana/Documents'
    )
    registerMockCommand('get_dimension_categories', () => [...DEFAULT_STATUS_CATEGORIES])
    registerMockCommand('list_source_files', () => [])
    registerMockCommand('save_app_settings', (args: any) => {
      savedSettings = args?.settings
      return undefined
    })

    render(<App />)
    await waitFor(() => {
      expect(screen.getByText('Importación y Procesamiento')).toBeInTheDocument()
    })

    const sidebar = screen.getByRole('complementary', { name: /Navegación principal/i })
    fireEvent.click(within(sidebar).getByRole('button', { name: /Configuración/i }))
    fireEvent.mouseDown(screen.getByRole('tab', { name: /Apariencia/i }))
    fireEvent.click(screen.getByRole('radio', { name: /Oscuro/i }))

    expect(document.documentElement.dataset.theme).toBe('dark')
    await waitFor(() => {
      expect(savedSettings).toMatchObject({ theme: 'dark' })
    })
  })

  it('restores the suggested folder from settings and persists it', async () => {
    const suggested = 'C:/Users/Ana/Documents'
    let savedSettings: any = null

    registerMockCommand('get_app_settings', () => ({
      defaultExportPath: 'D:/Ventas/Excel',
      onboardingCompleted: true,
      theme: 'light',
    }))
    registerMockCommand('get_suggested_export_folder', () => suggested)
    registerMockCommand('get_dimension_categories', () => [...DEFAULT_STATUS_CATEGORIES])
    registerMockCommand('list_source_files', () => [])
    registerMockCommand('validate_export_folder', () => undefined)
    registerMockCommand('save_app_settings', (args: any) => {
      savedSettings = args?.settings
      return undefined
    })

    render(<App />)

    await waitFor(() => {
      expect(screen.getByText('Importación y Procesamiento')).toBeInTheDocument()
    })

    const sidebar = screen.getByRole('complementary', { name: /Navegación principal/i })
    fireEvent.click(within(sidebar).getByRole('button', { name: /Configuración/i }))

    const resetButton = await screen.findByRole('button', { name: /^Restablecer ruta$/ })
    fireEvent.click(resetButton)

    await waitFor(() => {
      expect(savedSettings).toEqual({
        defaultExportPath: suggested,
        onboardingCompleted: true,
        theme: 'light',
      })
    })

    expect(screen.getAllByText(suggested).length).toBeGreaterThan(0)
    expect(screen.queryByRole('button', { name: /^Restablecer ruta$/ })).not.toBeInTheDocument()
  })

  it('opens the updates section with the installed version', async () => {
    registerOnboardingMocks({})
    registerMockCommand('get_update_context', () => ({
      currentVersion: '1.1.0',
      canAutoInstall: true,
      supportMessage: null,
      releaseUrl: 'https://example.com/releases',
      isDev: false,
      platform: 'linux',
    }))
    registerMockCommand('get_update_preferences', () => ({
      autoCheck: true,
      lastCheckedAt: null,
    }))
    registerMockCommand('save_update_preferences', () => undefined)

    render(<App />)

    expect(await screen.findByText(/¿Cómo quieres continuar\?/i)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('radio', { name: /Configuración rápida/i }))
    fireEvent.click(screen.getByRole('button', { name: /Continuar/i }))

    await screen.findByText('Importación y Procesamiento')

    const sidebar = screen.getByRole('complementary', { name: /Navegación principal/i })
    fireEvent.click(within(sidebar).getByRole('button', { name: /Actualizaciones/i }))

    expect(await screen.findByText('Versión y actualizaciones')).toBeInTheDocument()
    expect(screen.getByText('v1.1.0')).toBeInTheDocument()
    expect(screen.getByText('Datos 100% locales')).toBeInTheDocument()
  })
})
