import { describe, it, expect, vi, beforeEach } from 'vitest'
import { render, screen, fireEvent, act } from '@testing-library/react'
import { useEffect } from 'react'
import { UpdateBanner } from './UpdateBanner'
import { UpdatesProvider } from './UpdatesProvider'
import { useUpdates } from './useUpdates'
import { registerMockCommand, clearMockCommands } from '../../lib/tauri'
import { registerMockUpdater, clearMockUpdater } from '../../lib/updater'
import type { UpdateHandle } from '../../types/updates'

function makeHandle(version = '1.2.0'): UpdateHandle {
  return {
    info: {
      currentVersion: '1.1.0',
      version,
      body: 'Notas',
    },
    downloadAndInstall: vi.fn(async () => {}),
    close: vi.fn(async () => {}),
  }
}

function registerCommands() {
  registerMockCommand('get_update_context', () => ({
    currentVersion: '1.1.0',
    canAutoInstall: true,
    supportMessage: null,
    releaseUrl: 'https://example.com/releases',
    isDev: false,
    platform: 'linux',
  }))
  registerMockCommand('get_update_preferences', () => ({
    autoCheck: false,
    lastCheckedAt: null,
  }))
  registerMockCommand('save_update_preferences', () => undefined)
  registerMockCommand('open_release_page', () => undefined)
}

function BannerHarness({ onOpenUpdates }: { onOpenUpdates: () => void }) {
  const { initialized, checkNow } = useUpdates()
  useEffect(() => {
    if (initialized) void checkNow('manual')
  }, [initialized, checkNow])
  return <UpdateBanner onOpenUpdates={onOpenUpdates} />
}

function InstallHarness({ onOpenUpdates }: { onOpenUpdates: () => void }) {
  const { initialized, available, checkNow, installUpdate } = useUpdates()
  useEffect(() => {
    if (initialized) void checkNow('manual')
  }, [initialized, checkNow])
  useEffect(() => {
    if (available) void installUpdate()
  }, [available, installUpdate])
  return <UpdateBanner onOpenUpdates={onOpenUpdates} />
}

describe('UpdateBanner', () => {
  beforeEach(() => {
    clearMockCommands()
    clearMockUpdater()
  })

  it('renders nothing when there is no update', async () => {
    registerCommands()
    registerMockUpdater({ check: async () => null })

    const { container } = render(
      <UpdatesProvider>
        <BannerHarness onOpenUpdates={vi.fn()} />
      </UpdatesProvider>
    )
    await act(async () => {
      await Promise.resolve()
      await Promise.resolve()
    })

    expect(container).toBeEmptyDOMElement()
  })

  it('announces an available update and opens the updates section', async () => {
    const onOpen = vi.fn()
    registerCommands()
    registerMockUpdater({ check: async () => makeHandle() })

    render(
      <UpdatesProvider>
        <BannerHarness onOpenUpdates={onOpen} />
      </UpdatesProvider>
    )

    expect(await screen.findByText('Actualización disponible v1.2.0')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /Ver actualización/i }))
    expect(onOpen).toHaveBeenCalledTimes(1)
  })

  it('hides the banner for the session while keeping the rest of the app informed', async () => {
    registerCommands()
    registerMockUpdater({ check: async () => makeHandle() })

    render(
      <UpdatesProvider>
        <BannerHarness onOpenUpdates={vi.fn()} />
      </UpdatesProvider>
    )

    await screen.findByText('Actualización disponible v1.2.0')
    fireEvent.click(
      screen.getByRole('button', { name: /Ocultar aviso de actualización/i })
    )
    expect(
      screen.queryByText('Actualización disponible v1.2.0')
    ).not.toBeInTheDocument()
  })

  it('offers a restart once the update is installed', async () => {
    const relaunch = vi.fn(async () => {})
    registerCommands()
    registerMockUpdater({ check: async () => makeHandle(), relaunch })

    render(
      <UpdatesProvider>
        <InstallHarness onOpenUpdates={vi.fn()} />
      </UpdatesProvider>
    )

    expect(
      await screen.findByText('Actualización lista para aplicarse')
    ).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /Reiniciar ahora/i }))
    expect(relaunch).toHaveBeenCalledTimes(1)
  })
})
