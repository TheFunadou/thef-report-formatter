import type { Update, DownloadEvent } from '@tauri-apps/plugin-updater'
import type { UpdateHandle, UpdateProgress } from '../types/updates'

const CHECK_TIMEOUT_MS = 15_000
const DOWNLOAD_TIMEOUT_MS = 5 * 60_000

interface MockUpdaterHandlers {
  check?: () => Promise<UpdateHandle | null>
  downloadAndInstall?: (
    handle: UpdateHandle,
    onProgress: (progress: UpdateProgress) => void
  ) => Promise<void>
  close?: (handle: UpdateHandle) => Promise<void>
  relaunch?: () => Promise<void>
}

let mockHandlers: MockUpdaterHandlers | null = null

/**
 * Registers updater plugin mocks so component tests never touch the network.
 */
export function registerMockUpdater(handlers: MockUpdaterHandlers): void {
  mockHandlers = { ...mockHandlers, ...handlers }
}

export function clearMockUpdater(): void {
  mockHandlers = null
}

function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

function toHandle(update: Update): UpdateHandle {
  return {
    info: {
      currentVersion: update.currentVersion,
      version: update.version,
      date: update.date,
      body: update.body,
    },
    downloadAndInstall: async (onProgress) => {
      let total: number | undefined
      let downloaded = 0
      let started = false

      await update.downloadAndInstall(
        (event: DownloadEvent) => {
          if (event.event === 'Started') {
            started = true
            total = event.data.contentLength
            downloaded = 0
            onProgress({ downloaded, total })
            return
          }

          if (event.event === 'Progress') {
            if (!started) {
              started = true
              onProgress({ downloaded, total })
            }
            downloaded += event.data.chunkLength
            onProgress({ downloaded, total })
          }
        },
        { timeout: DOWNLOAD_TIMEOUT_MS, restartAfterInstall: true }
      )

      onProgress({ downloaded, total })
    },
    close: () => update.close(),
  }
}

/**
 * Checks the configured update endpoint. A `null` result means the installed
 * version is current.
 */
export async function checkForUpdateApi(): Promise<UpdateHandle | null> {
  if (mockHandlers?.check) {
    return await mockHandlers.check()
  }

  if (!isTauriRuntime()) {
    throw new Error('La comprobación de actualizaciones requiere la aplicación de escritorio.')
  }

  const { check } = await import('@tauri-apps/plugin-updater')
  const update = await check({ timeout: CHECK_TIMEOUT_MS })
  return update ? toHandle(update) : null
}

/**
 * Downloads and installs an announced update, reporting normalized progress.
 */
export async function downloadAndInstallUpdateApi(
  handle: UpdateHandle,
  onProgress: (progress: UpdateProgress) => void
): Promise<void> {
  if (mockHandlers?.downloadAndInstall) {
    return await mockHandlers.downloadAndInstall(handle, onProgress)
  }

  return await handle.downloadAndInstall(onProgress)
}

export async function closeUpdateApi(handle: UpdateHandle): Promise<void> {
  if (mockHandlers?.close) {
    return await mockHandlers.close(handle)
  }

  try {
    await handle.close()
  } catch (error) {
    console.warn('No se pudo liberar el recurso de actualización:', error)
  }
}

export async function relaunchAppApi(): Promise<void> {
  if (mockHandlers?.relaunch) {
    return await mockHandlers.relaunch()
  }

  if (!isTauriRuntime()) {
    throw new Error('El reinicio de la aplicación requiere la aplicación de escritorio.')
  }

  const { relaunch } = await import('@tauri-apps/plugin-process')
  await relaunch()
}
