export type Theme = 'light' | 'dark'

const THEME_CACHE_KEY = 'chatgr-theme'

/** Reads the pre-paint cache. It is only a hint; SQLite remains the source. */
export function readCachedTheme(): Theme {
  try {
    return window.localStorage.getItem(THEME_CACHE_KEY) === 'dark' ? 'dark' : 'light'
  } catch {
    return 'light'
  }
}

/** Applies the theme to the document and remembers it to avoid a flash. */
export function applyTheme(theme: Theme): void {
  try {
    window.localStorage.setItem(THEME_CACHE_KEY, theme)
  } catch {
    // Private mode or storage disabled: the visual theme still applies.
  }

  if (typeof document !== 'undefined') {
    document.documentElement.dataset.theme = theme
    document.documentElement.style.colorScheme = theme
  }

  void syncNativeWindowTheme(theme)
}

/**
 * Keeps the native window chrome in sync when running inside Tauri. Failing is
 * harmless: older platforms and the browser preview simply ignore it.
 */
async function syncNativeWindowTheme(theme: Theme): Promise<void> {
  if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return

  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window')
    await getCurrentWindow().setTheme(theme)
  } catch {
    // The window theme is optional; the in-app theme already changed.
  }
}

export function toggleTheme(theme: Theme): Theme {
  return theme === 'dark' ? 'light' : 'dark'
}

export function themeLabel(theme: Theme): string {
  return theme === 'dark' ? 'Oscuro' : 'Claro'
}
