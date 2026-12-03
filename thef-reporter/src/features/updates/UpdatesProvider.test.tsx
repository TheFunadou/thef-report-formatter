import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { render, screen, fireEvent, act } from '@testing-library/react'
import { UpdatesProvider } from './UpdatesProvider'
import { useUpdates } from './useUpdates'
import { registerMockCommand, clearMockCommands } from '../../lib/tauri'
import { registerMockUpdater, clearMockUpdater } from '../../lib/updater'
import type { UpdateHandle } from '../../types/updates'

const updateContext = {
  currentVersion: '1.1.0',
  canAutoInstall: true,
  supportMessage: null,
  releaseUrl: 'https://example.com/releases',
  isDev: false,
  platform: 'linux' as const,
}

function makeHandle(version: string, close = vi.fn()): UpdateHandle {
  return {
    info: {
      currentVersion: '1.1.0',
      version,
      date: '2026-12-15T18:00:00Z',
      body: 'Mejoras y correcciones.',
    },
    downloadAndInstall: vi.fn(async () => {}),
    close,
  }
}

function registerCommands(preferences = { autoCheck: true, lastCheckedAt: null as string | null }) {
  registerMockCommand('get_update_context', () => updateContext)
  registerMockCommand('get_update_preferences', () => preferences)
  registerMockCommand('save_update_preferences', () => undefined)
  registerMockCommand('open_release_page', () => undefined)
}

function Harness() {
  const updates = useUpdates()
  return (
    <div>
      <span data-testid="version">{updates.context?.currentVersion ?? 'none'}</span>
      <span data-testid="status">{updates.status}</span>
      <span data-testid="checked">{updates.lastCheckedAt ?? 'never'}</span>
      <span data-testid="available">{updates.available?.version ?? 'none'}</span>
      <span data-testid="ready">{String(updates.readyToRestart)}</span>
      <span data-testid="progress">
        {updates.progress
          ? `${updates.progress.downloaded}/${updates.progress.total ?? '?'}`
          : 'none'}
      </span>
      <button type="button" onClick={() => void updates.checkNow('manual')}>
        manual
      </button>
      <button type="button" onClick={() => void updates.installUpdate()}>
        install
      </button>
    </div>
  )
}

async function flush() {
  await act(async () => {
    await Promise.resolve()
    await Promise.resolve()
    await Promise.resolve()
  })
}

describe('UpdatesProvider', () => {
  beforeEach(() => {
    clearMockCommands()
    clearMockUpdater()
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('loads context and preferences and checks automatically after 8 seconds', async () => {
    vi.useFakeTimers()
    const check = vi.fn(async () => null)
    registerCommands()
    registerMockUpdater({ check })

    render(
      <UpdatesProvider>
        <Harness />
      </UpdatesProvider>
    )
    await flush()

    expect(screen.getByTestId('version')).toHaveTextContent('1.1.0')
    expect(check).not.toHaveBeenCalled()

    await act(async () => {
      vi.advanceTimersByTime(7_999)
    })
    expect(check).not.toHaveBeenCalled()

    await act(async () => {
      vi.advanceTimersByTime(1)
    })
    await flush()

    expect(check).toHaveBeenCalledTimes(1)
    expect(screen.getByTestId('status')).toHaveTextContent('up-to-date')
    expect(screen.getByTestId('checked')).not.toHaveTextContent('never')
  })

  it('does not check automatically when the preference is disabled', async () => {
    vi.useFakeTimers()
    const check = vi.fn(async () => null)
    registerCommands({ autoCheck: false, lastCheckedAt: null })
    registerMockUpdater({ check })

    render(
      <UpdatesProvider>
        <Harness />
      </UpdatesProvider>
    )
    await flush()

    await act(async () => {
      vi.advanceTimersByTime(8_000)
    })
    await flush()

    expect(check).not.toHaveBeenCalled()
  })

  it('runs a manual check, announces the update and stores the timestamp', async () => {
    const handle = makeHandle('1.2.0')
    const check = vi.fn(async () => handle)
    registerCommands()
    registerMockUpdater({ check })

    render(
      <UpdatesProvider>
        <Harness />
      </UpdatesProvider>
    )
    await flush()

    await act(async () => {
      fireEvent.click(screen.getByRole('button', { name: 'manual' }))
    })
    await flush()

    expect(screen.getByTestId('available')).toHaveTextContent('1.2.0')
    expect(screen.getByTestId('status')).toHaveTextContent('available')
    expect(screen.getByTestId('checked')).not.toHaveTextContent('never')
  })

  it('closes the previous update handle when a newer check replaces it', async () => {
    const firstClose = vi.fn(async () => {})
    const secondClose = vi.fn(async () => {})
    const first = makeHandle('1.2.0', firstClose)
    const second = makeHandle('1.2.1', secondClose)
    const check = vi
      .fn<() => Promise<UpdateHandle | null>>()
      .mockResolvedValueOnce(first)
      .mockResolvedValueOnce(second)
    registerCommands()
    registerMockUpdater({ check })

    render(
      <UpdatesProvider>
        <Harness />
      </UpdatesProvider>
    )
    await flush()

    await act(async () => {
      fireEvent.click(screen.getByRole('button', { name: 'manual' }))
    })
    await flush()
    await act(async () => {
      fireEvent.click(screen.getByRole('button', { name: 'manual' }))
    })
    await flush()

    expect(firstClose).toHaveBeenCalledTimes(1)
    expect(screen.getByTestId('available')).toHaveTextContent('1.2.1')
  })

  it('reports download progress and marks the update ready to restart', async () => {
    const handle = makeHandle('1.2.0')
    registerCommands()
    registerMockUpdater({
      check: async () => handle,
      downloadAndInstall: async (_handle, onProgress) => {
        onProgress({ downloaded: 25, total: 100 })
        onProgress({ downloaded: 75, total: 100 })
      },
    })

    render(
      <UpdatesProvider>
        <Harness />
      </UpdatesProvider>
    )
    await flush()

    await act(async () => {
      fireEvent.click(screen.getByRole('button', { name: 'manual' }))
    })
    await flush()
    await act(async () => {
      fireEvent.click(screen.getByRole('button', { name: 'install' }))
    })
    await flush()

    expect(screen.getByTestId('progress')).toHaveTextContent('75/100')
    expect(screen.getByTestId('ready')).toHaveTextContent('true')
    expect(screen.getByTestId('status')).toHaveTextContent('ready')
  })

  it('keeps automatic check failures quiet and exposes them as a background error', async () => {
    vi.useFakeTimers()
    registerCommands()
    registerMockUpdater({
      check: async () => {
        throw new Error('network timeout')
      },
    })

    function ErrorHarness() {
      const updates = useUpdates()
      return (
        <div>
          <span data-testid="status">{updates.status}</span>
          <span data-testid="error">{updates.error?.background ? 'background' : 'none'}</span>
        </div>
      )
    }

    render(
      <UpdatesProvider>
        <ErrorHarness />
      </UpdatesProvider>
    )
    await flush()

    await act(async () => {
      vi.advanceTimersByTime(8_000)
    })
    await flush()

    expect(screen.getByTestId('status')).toHaveTextContent('idle')
    expect(screen.getByTestId('error')).toHaveTextContent('background')
  })
})
