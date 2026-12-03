import React, {
  createContext,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react'
import type {
  UpdateCheckTrigger,
  UpdateContext,
  UpdateError,
  UpdateHandle,
  UpdateInfo,
  UpdatePreferences,
  UpdateProgress,
} from '../../types/updates'
import {
  getUpdateContextApi,
  getUpdatePreferencesApi,
  openReleasePageApi,
  saveUpdatePreferencesApi,
} from '../../lib/tauri'
import {
  checkForUpdateApi,
  closeUpdateApi,
  downloadAndInstallUpdateApi,
  relaunchAppApi,
} from '../../lib/updater'

const FIRST_CHECK_DELAY_MS = 8_000
const CHECK_INTERVAL_MS = 6 * 60 * 60 * 1000

export interface UpdatesContextValue {
  initialized: boolean
  initializing: boolean
  initializationError: string | null
  context: UpdateContext | null
  autoCheck: boolean
  checking: boolean
  downloading: boolean
  available: UpdateInfo | null
  progress: UpdateProgress | null
  readyToRestart: boolean
  upToDate: boolean
  lastCheckedAt: string | null
  error: UpdateError | null
  status: 'idle' | 'checking' | 'available' | 'downloading' | 'ready' | 'up-to-date'
  dismissedVersion: string | null
  checkNow: (trigger: UpdateCheckTrigger) => Promise<void>
  installUpdate: () => Promise<void>
  relaunch: () => Promise<void>
  setAutoCheck: (enabled: boolean) => void
  dismissBanner: () => void
  openReleasePage: () => Promise<void>
  retryInitialization: () => Promise<void>
}

export const UpdatesContext = createContext<UpdatesContextValue | null>(null)

function errorMessage(error: unknown): string {
  if (error instanceof Error) return error.message
  if (typeof error === 'string') return error
  return 'Error desconocido'
}

function describeCheckError(error: unknown): string {
  const raw = errorMessage(error)
  if (/network|connect|dns|timeout|timed out|request|offline|fetch/i.test(raw)) {
    return 'No se pudo conectar con el servidor de actualizaciones. Revisa tu conexión e inténtalo de nuevo.'
  }
  if (/404|not found|manifest|endpoint/i.test(raw)) {
    return 'Todavía no hay un manifiesto de actualizaciones publicado. Inténtalo más tarde.'
  }
  if (/signature|verify|firma|invalid/i.test(raw)) {
    return 'La actualización no superó la verificación de seguridad y no se instalará.'
  }
  return 'No se pudo comprobar si hay una nueva versión. Inténtalo de nuevo.'
}

function describeDownloadError(error: unknown): string {
  const raw = errorMessage(error)
  if (/signature|verify|firma/i.test(raw)) {
    return 'La actualización no superó la verificación de seguridad y no se instalará.'
  }
  return 'No se pudo descargar la actualización. Puedes reintentarlo o abrir la página de descargas.'
}

interface UpdatesProviderProps {
  children: React.ReactNode
}

export const UpdatesProvider: React.FC<UpdatesProviderProps> = ({ children }) => {
  const [context, setContext] = useState<UpdateContext | null>(null)
  const [initializing, setInitializing] = useState(true)
  const [initializationError, setInitializationError] = useState<string | null>(null)
  const [autoCheck, setAutoCheckState] = useState(true)
  const [checking, setChecking] = useState(false)
  const [downloading, setDownloading] = useState(false)
  const [available, setAvailable] = useState<UpdateInfo | null>(null)
  const [progress, setProgress] = useState<UpdateProgress | null>(null)
  const [readyToRestart, setReadyToRestart] = useState(false)
  const [upToDate, setUpToDate] = useState(false)
  const [lastCheckedAt, setLastCheckedAt] = useState<string | null>(null)
  const [error, setError] = useState<UpdateError | null>(null)
  const [dismissedVersion, setDismissedVersion] = useState<string | null>(null)

  const mountedRef = useRef(true)
  const updateHandleRef = useRef<UpdateHandle | null>(null)
  const checkingRef = useRef(false)
  const downloadingRef = useRef(false)
  const contextRef = useRef<UpdateContext | null>(null)
  const preferencesRef = useRef<UpdatePreferences>({
    autoCheck: true,
    lastCheckedAt: null,
  })

  const persistPreferences = useCallback(async (preferences: UpdatePreferences) => {
    try {
      await saveUpdatePreferencesApi(preferences)
    } catch (persistError) {
      console.warn('No se pudieron guardar las preferencias de actualización:', persistError)
    }
  }, [])

  const initialize = useCallback(async () => {
    setInitializing(true)
    setInitializationError(null)
    try {
      const [loadedContext, loadedPreferences] = await Promise.all([
        getUpdateContextApi(),
        getUpdatePreferencesApi(),
      ])
      if (!mountedRef.current) return

      contextRef.current = loadedContext
      preferencesRef.current = loadedPreferences
      setContext(loadedContext)
      setAutoCheckState(loadedPreferences.autoCheck)
      setLastCheckedAt(loadedPreferences.lastCheckedAt)
    } catch (initError) {
      if (!mountedRef.current) return
      setInitializationError(
        'No se pudieron cargar los datos de actualización. Revisa la instalación e inténtalo de nuevo.'
      )
      console.warn('Update initialization failed:', initError)
    } finally {
      if (mountedRef.current) setInitializing(false)
    }
  }, [])

  useEffect(() => {
    mountedRef.current = true
    void initialize()

    return () => {
      mountedRef.current = false
      const handle = updateHandleRef.current
      updateHandleRef.current = null
      if (handle) void closeUpdateApi(handle)
    }
  }, [initialize])

  const checkNow = useCallback(
    async (trigger: UpdateCheckTrigger) => {
      if (checkingRef.current || downloadingRef.current) return
      if (!contextRef.current) return

      checkingRef.current = true
      setChecking(true)
      setError(null)

      try {
        const update = await checkForUpdateApi()
        if (!mountedRef.current) {
          if (update) await closeUpdateApi(update)
          return
        }

        const checkedAt = new Date().toISOString()
        const previousHandle = updateHandleRef.current
        updateHandleRef.current = update

        if (update) {
          if (previousHandle && previousHandle !== update) {
            await closeUpdateApi(previousHandle)
          }
          setAvailable(update.info)
          setProgress(null)
          setReadyToRestart(false)
          setDismissedVersion(null)
          setUpToDate(false)
        } else {
          if (previousHandle) await closeUpdateApi(previousHandle)
          setAvailable(null)
          setReadyToRestart(false)
          setUpToDate(true)
        }

        const nextPreferences: UpdatePreferences = {
          ...preferencesRef.current,
          lastCheckedAt: checkedAt,
        }
        preferencesRef.current = nextPreferences
        setLastCheckedAt(checkedAt)
        void persistPreferences(nextPreferences)
      } catch (checkError) {
        if (!mountedRef.current) return
        const message = describeCheckError(checkError)
        setError({
          scope: 'check',
          message,
          detail: errorMessage(checkError),
          background: trigger === 'auto',
        })
        if (trigger === 'manual') setUpToDate(false)
      } finally {
        checkingRef.current = false
        if (mountedRef.current) setChecking(false)
      }
    },
    [persistPreferences]
  )

  useEffect(() => {
    if (initializing || !context || !autoCheck || context.isDev) return

    const firstCheck = window.setTimeout(() => {
      void checkNow('auto')
    }, FIRST_CHECK_DELAY_MS)
    const interval = window.setInterval(() => {
      void checkNow('auto')
    }, CHECK_INTERVAL_MS)

    return () => {
      window.clearTimeout(firstCheck)
      window.clearInterval(interval)
    }
  }, [initializing, context, autoCheck, checkNow])

  const installUpdate = useCallback(async () => {
    const handle = updateHandleRef.current
    if (!handle || downloadingRef.current) return

    downloadingRef.current = true
    setDownloading(true)
    setError(null)
    setProgress({ downloaded: 0 })

    try {
      await downloadAndInstallUpdateApi(handle, (nextProgress) => {
        if (mountedRef.current) setProgress(nextProgress)
      })
      if (!mountedRef.current) return
      setReadyToRestart(true)
      updateHandleRef.current = null
      void closeUpdateApi(handle)
    } catch (downloadError) {
      if (!mountedRef.current) return
      setError({
        scope: 'download',
        message: describeDownloadError(downloadError),
        detail: errorMessage(downloadError),
        background: false,
      })
    } finally {
      downloadingRef.current = false
      if (mountedRef.current) setDownloading(false)
    }
  }, [])

  const relaunch = useCallback(async () => {
    setError(null)
    try {
      await relaunchAppApi()
    } catch (relaunchError) {
      if (!mountedRef.current) return
      setError({
        scope: 'download',
        message:
          'No se pudo reiniciar la aplicación automáticamente. Ciérrala y ábrela de nuevo para aplicar la actualización.',
        detail: errorMessage(relaunchError),
        background: false,
      })
    }
  }, [])

  const setAutoCheck = useCallback(
    (enabled: boolean) => {
      const nextPreferences: UpdatePreferences = {
        ...preferencesRef.current,
        autoCheck: enabled,
      }
      preferencesRef.current = nextPreferences
      setAutoCheckState(enabled)
      void persistPreferences(nextPreferences)
    },
    [persistPreferences]
  )

  const dismissBanner = useCallback(() => {
    if (available) setDismissedVersion(available.version)
  }, [available])

  const openReleasePage = useCallback(async () => {
    try {
      await openReleasePageApi()
    } catch (openError) {
      if (!mountedRef.current) return
      setError({
        scope: 'check',
        message:
          'No se pudo abrir la página de descargas en el navegador. Visita github.com/TheFunadou/thef-report-formatter/releases.',
        detail: errorMessage(openError),
        background: false,
      })
    }
  }, [])

  const status: UpdatesContextValue['status'] = readyToRestart
    ? 'ready'
    : downloading
      ? 'downloading'
      : checking
        ? 'checking'
        : available
          ? 'available'
          : upToDate
            ? 'up-to-date'
            : 'idle'

  const value = useMemo<UpdatesContextValue>(
    () => ({
      initialized: context !== null,
      initializing,
      initializationError,
      context,
      autoCheck,
      checking,
      downloading,
      available,
      progress,
      readyToRestart,
      upToDate,
      lastCheckedAt,
      error,
      status,
      checkNow,
      installUpdate,
      relaunch,
      setAutoCheck,
      dismissBanner,
      openReleasePage,
      retryInitialization: initialize,
      dismissedVersion,
    }),
    [
      context,
      initializing,
      initializationError,
      autoCheck,
      checking,
      downloading,
      available,
      progress,
      readyToRestart,
      upToDate,
      lastCheckedAt,
      error,
      status,
      checkNow,
      installUpdate,
      relaunch,
      setAutoCheck,
      dismissBanner,
      openReleasePage,
      initialize,
      dismissedVersion,
    ]
  )

  return <UpdatesContext.Provider value={value}>{children}</UpdatesContext.Provider>
}
