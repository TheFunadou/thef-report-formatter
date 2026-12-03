import { describe, it, expect, vi, beforeEach } from 'vitest'
import { render, screen, fireEvent, act } from '@testing-library/react'
import { UpdatesScreen } from './UpdatesScreen'
import { UpdatesProvider } from './UpdatesProvider'
import { registerMockCommand, clearMockCommands } from '../../lib/tauri'
import { registerMockUpdater, clearMockUpdater } from '../../lib/updater'
import type { UpdateContext, UpdateHandle } from '../../types/updates'

const baseContext: UpdateContext = {
  currentVersion: '1.1.0',
  canAutoInstall: true,
  supportMessage: null,
  releaseUrl: 'https://example.com/releases',
  isDev: false,
  platform: 'linux',
}

function makeHandle(
  version = '1.2.0',
  close = vi.fn(async () => {})
): UpdateHandle {
  return {
    info: {
      currentVersion: '1.1.0',
      version,
      date: '2026-12-15T18:00:00Z',
      body: 'Corrige <b>importante</b> y mejora el rendimiento.',
    },
    downloadAndInstall: vi.fn(async () => {}),
    close,
  }
}

function renderScreen(options?: {
  context?: Partial<UpdateContext>
  autoCheck?: boolean
  check?: () => Promise<UpdateHandle | null>
  download?: (handle: UpdateHandle, onProgress: (p: any) => void) => Promise<void>
  relaunch?: () => Promise<void>
  savePreferences?: (args: any) => void
}) {
  const context = { ...baseContext, ...options?.context }
  registerMockCommand('get_update_context', () => context)
  registerMockCommand('get_update_preferences', () => ({
    autoCheck: options?.autoCheck ?? true,
    lastCheckedAt: '2026-12-01T10:00:00Z',
  }))
  registerMockCommand('save_update_preferences', (args: any) => {
    options?.savePreferences?.(args?.preferences)
    return undefined
  })
  registerMockCommand('open_release_page', () => undefined)
  registerMockUpdater({
    check: options?.check ?? (async () => null),
    downloadAndInstall: options?.download,
    relaunch: options?.relaunch,
  })

  return render(
    <UpdatesProvider>
      <UpdatesScreen />
    </UpdatesProvider>
  )
}

describe('UpdatesScreen', () => {
  beforeEach(() => {
    clearMockCommands()
    clearMockUpdater()
  })

  it('shows the installed version and reports when the app is up to date', async () => {
    const savePreferences = vi.fn()
    renderScreen({ savePreferences })
    expect(await screen.findByText('v1.1.0')).toBeInTheDocument()
    expect(screen.getByText(/Última comprobación:/)).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /Buscar actualizaciones/i }))
    expect(
      await screen.findByText('Tienes la versión más reciente publicada.')
    ).toBeInTheDocument()
    expect(savePreferences).toHaveBeenCalledWith(
      expect.objectContaining({ autoCheck: true })
    )
  })

  it('renders release notes as plain text and downloads with progress', async () => {
    let finishDownload: (() => void) | undefined
    const gate = new Promise<void>((resolve) => {
      finishDownload = resolve
    })
    const handle = makeHandle()
    const relaunch = vi.fn(async () => {})
    renderScreen({
      check: async () => handle,
      download: async (_handle, onProgress) => {
        onProgress({ downloaded: 50, total: 100 })
        await gate
      },
      relaunch,
    })

    await screen.findByText('v1.1.0')
    fireEvent.click(screen.getByRole('button', { name: /Buscar actualizaciones/i }))
    expect(await screen.findByText('Nueva versión v1.2.0')).toBeInTheDocument()
    expect(screen.getByText(/Corrige <b>importante<\/b>/)).toBeInTheDocument()
    expect(screen.queryByText('importante', { exact: true })).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /Descargar e instalar/i }))
    expect(await screen.findByText(/50%/)).toBeInTheDocument()
    expect(
      screen.getByRole('progressbar', { name: /Progreso de descarga/i })
    ).toHaveAttribute('aria-valuenow', '50')

    await act(async () => {
      finishDownload?.()
      await Promise.resolve()
    })

    expect(await screen.findByText('Reiniciar ahora')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /Reiniciar ahora/i }))
    expect(relaunch).toHaveBeenCalledTimes(1)
  })

  it('persists the automatic check preference when toggled', async () => {
    const savePreferences = vi.fn()
    renderScreen({ savePreferences })
    await screen.findByText('v1.1.0')

    const checkbox = screen.getByRole('checkbox', {
      name: /Buscar actualizaciones automáticamente/i,
    })
    expect(checkbox).toBeChecked()
    fireEvent.click(checkbox)

    expect(savePreferences).toHaveBeenCalledWith(
      expect.objectContaining({ autoCheck: false })
    )
  })

  it('explains when the package cannot install updates itself', async () => {
    renderScreen({
      context: {
        canAutoInstall: false,
        supportMessage:
          'La actualización automática solo está disponible en la versión AppImage.',
      },
      check: async () => makeHandle(),
    })

    await screen.findByText('v1.1.0')
    fireEvent.click(screen.getByRole('button', { name: /Buscar actualizaciones/i }))
    expect(
      await screen.findByText('Instalación automática no disponible')
    ).toBeInTheDocument()
    expect(screen.getByText(/solo está disponible en la versión AppImage/i)).toBeInTheDocument()
    expect(
      screen.getByRole('button', { name: /Abrir página de descargas/i })
    ).toBeInTheDocument()
  })

  it('shows an actionable error and technical detail when a manual check fails', async () => {
    renderScreen({
      check: async () => {
        throw new Error('network timeout while requesting latest.json')
      },
    })

    await screen.findByText('v1.1.0')
    fireEvent.click(screen.getByRole('button', { name: /Buscar actualizaciones/i }))

    expect(
      await screen.findByText(/No se pudo conectar con el servidor de actualizaciones/i)
    ).toBeInTheDocument()
    expect(screen.getByText('Detalle técnico')).toBeInTheDocument()
  })

  it('shows the Windows restart warning before installing', async () => {
    renderScreen({
      context: { platform: 'windows' },
      check: async () => makeHandle(),
    })

    await screen.findByText('v1.1.0')
    fireEvent.click(screen.getByRole('button', { name: /Buscar actualizaciones/i }))
    await screen.findByText('Nueva versión v1.2.0')

    expect(
      screen.getByText(/La aplicación se cerrará y volverá a abrir/i)
    ).toBeInTheDocument()
  })
})
