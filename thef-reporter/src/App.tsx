import { useState, useEffect } from 'react'
import type { DimensionCategory } from './types/dimensions'
import {
  DEFAULT_STATUS_CATEGORIES,
  DEFAULT_PRIORITY_CATEGORIES,
  DEFAULT_SOURCE_CATEGORIES,
  DEFAULT_MEDIUM_CATEGORIES,
} from './constants/defaultDimensions'
import { OnboardingWizard } from './features/onboarding/components/OnboardingWizard'
import { AppLayout } from './components/layout/AppLayout'
import { HomeScreen } from './features/home/components/HomeScreen'
import { LibraryScreen } from './features/library/components/LibraryScreen'
import { SettingsScreen } from './features/settings/components/SettingsScreen'
import { UpdatesProvider } from './features/updates/UpdatesProvider'
import { UpdatesScreen } from './features/updates/UpdatesScreen'
import type { NavSection } from './components/layout/AppSidebar'
import type { LibraryTab } from './types/library'
import {
  completeOnboardingApi,
  getAppSettingsApi,
  saveAppSettingsApi,
  getSuggestedExportFolderApi,
  getDimensionCategoriesApi,
  saveDimensionCategoriesApi,
  resetDimensionCategoriesApi,
} from './lib/tauri'
import { applyTheme, readCachedTheme, toggleTheme, type Theme } from './lib/theme'

export function App() {
  const [loading, setLoading] = useState(true)
  const [hasCompletedOnboarding, setHasCompletedOnboarding] = useState(false)
  const [activeSection, setActiveSection] = useState<NavSection>('home')
  const [libraryTab, setLibraryTab] = useState<LibraryTab>('sources')

  const [loadedFileFromLibrary, setLoadedFileFromLibrary] = useState<{
    path: string
    name: string
    size: number
  } | null>(null)
  const [exportPath, setExportPath] = useState('')
  const [suggestedExportPath, setSuggestedExportPath] = useState('')
  const [theme, setTheme] = useState<Theme>(() => readCachedTheme())
  const [statuses, setStatuses] = useState<DimensionCategory[]>(DEFAULT_STATUS_CATEGORIES)
  const [priorities, setPriorities] = useState<DimensionCategory[]>(DEFAULT_PRIORITY_CATEGORIES)
  const [sources, setSources] = useState<DimensionCategory[]>(DEFAULT_SOURCE_CATEGORIES)
  const [mediums, setMediums] = useState<DimensionCategory[]>(DEFAULT_MEDIUM_CATEGORIES)

  // Load persistent settings, categories and the OS default folder on startup.
  useEffect(() => {
    async function loadData() {
      try {
        const [settingsResult, categoriesResult, suggestedResult] = await Promise.allSettled([
          getAppSettingsApi(),
          getDimensionCategoriesApi(),
          getSuggestedExportFolderApi(),
        ])

        if (categoriesResult.status === 'fulfilled' && categoriesResult.value.length > 0) {
          const allCategories = categoriesResult.value
          const s = allCategories.filter((c) => c.dimension === 'status')
          const p = allCategories.filter((c) => c.dimension === 'priority')
          const src = allCategories.filter((c) => c.dimension === 'source')
          const m = allCategories.filter((c) => c.dimension === 'medium')

          if (s.length > 0) setStatuses(s)
          if (p.length > 0) setPriorities(p)
          if (src.length > 0) setSources(src)
          if (m.length > 0) setMediums(m)
        }

        const suggested = suggestedResult.status === 'fulfilled' ? suggestedResult.value : ''
        setSuggestedExportPath(suggested)

        const settings = settingsResult.status === 'fulfilled' ? settingsResult.value : null
        if (settings) {
          setExportPath(settings.defaultExportPath || suggested)
          setHasCompletedOnboarding(settings.onboardingCompleted)
          const loadedTheme: Theme = settings.theme === 'dark' ? 'dark' : 'light'
          setTheme(loadedTheme)
          applyTheme(loadedTheme)
        } else {
          setExportPath(suggested)
          applyTheme(readCachedTheme())
        }
      } finally {
        setLoading(false)
      }
    }

    loadData()
  }, [])

  const handleCompleteOnboarding = async (config: {
    exportPath: string
    statuses: DimensionCategory[]
    priorities: DimensionCategory[]
    sources: DimensionCategory[]
    mediums: DimensionCategory[]
  }) => {
    if (!config.exportPath.trim()) {
      throw new Error(
        'Selecciona una carpeta de exportación válida antes de terminar la configuración.'
      )
    }

    await completeOnboardingApi({
      settings: {
        defaultExportPath: config.exportPath,
        onboardingCompleted: true,
        theme,
      },
      statuses: config.statuses,
      priorities: config.priorities,
      sources: config.sources,
      mediums: config.mediums,
    })

    setExportPath(config.exportPath)
    setStatuses(config.statuses)
    setPriorities(config.priorities)
    setSources(config.sources)
    setMediums(config.mediums)
    setHasCompletedOnboarding(true)
    setActiveSection('home')
  }

  const handleToggleTheme = () => {
    const next = toggleTheme(theme)
    setTheme(next)
    applyTheme(next)
    void saveAppSettingsApi({
      defaultExportPath: exportPath,
      onboardingCompleted: hasCompletedOnboarding,
      theme: next,
    }).catch((error) => {
      console.warn('Failed to save theme to SQLite:', error)
    })
  }

  const handleUpdateTheme = (next: Theme) => {
    if (next === theme) return
    setTheme(next)
    applyTheme(next)
    void saveAppSettingsApi({
      defaultExportPath: exportPath,
      onboardingCompleted: hasCompletedOnboarding,
      theme: next,
    }).catch((error) => {
      console.warn('Failed to save theme to SQLite:', error)
    })
  }

  const handleUpdateExportPath = async (newPath: string) => {
    setExportPath(newPath)
    try {
      await saveAppSettingsApi({
        defaultExportPath: newPath,
        onboardingCompleted: hasCompletedOnboarding,
        theme,
      })
    } catch (err) {
      console.warn('Failed to save export path to SQLite:', err)
    }
  }

  const handleOpenLibrary = (tab?: LibraryTab) => {
    if (tab) setLibraryTab(tab)
    setActiveSection('files')
  }

  const handleUpdateStatuses = async (updated: DimensionCategory[]) => {
    setStatuses(updated)
    try {
      await saveDimensionCategoriesApi('status', updated)
    } catch (err) {
      console.warn('Failed to save statuses to SQLite:', err)
    }
  }

  const handleUpdatePriorities = async (updated: DimensionCategory[]) => {
    setPriorities(updated)
    try {
      await saveDimensionCategoriesApi('priority', updated)
    } catch (err) {
      console.warn('Failed to save priorities to SQLite:', err)
    }
  }

  const handleUpdateSources = async (updated: DimensionCategory[]) => {
    setSources(updated)
    try {
      await saveDimensionCategoriesApi('source', updated)
    } catch (err) {
      console.warn('Failed to save sources to SQLite:', err)
    }
  }

  const handleUpdateMediums = async (updated: DimensionCategory[]) => {
    setMediums(updated)
    try {
      await saveDimensionCategoriesApi('medium', updated)
    } catch (err) {
      console.warn('Failed to save mediums to SQLite:', err)
    }
  }

  const handleResetAllDefaults = async () => {
    try {
      const resetCategories = await resetDimensionCategoriesApi()
      if (resetCategories && resetCategories.length > 0) {
        setStatuses(resetCategories.filter((c) => c.dimension === 'status'))
        setPriorities(resetCategories.filter((c) => c.dimension === 'priority'))
        setSources(resetCategories.filter((c) => c.dimension === 'source'))
        setMediums(resetCategories.filter((c) => c.dimension === 'medium'))
        return
      }
    } catch {
      // Fallback
    }

    setStatuses(DEFAULT_STATUS_CATEGORIES)
    setPriorities(DEFAULT_PRIORITY_CATEGORIES)
    setSources(DEFAULT_SOURCE_CATEGORIES)
    setMediums(DEFAULT_MEDIUM_CATEGORIES)
  }

  if (loading) {
    return (
      <div className="flex h-screen w-screen items-center justify-center bg-paper">
        <div className="flex items-center gap-3 text-xs font-medium text-ink-500">
          <span className="size-4 animate-spin rounded-full border-2 border-line-strong border-t-signal-600" />
          Cargando configuración...
        </div>
      </div>
    )
  }

  // 1. If onboarding is not completed, show the 6-step Onboarding Wizard
  if (!hasCompletedOnboarding) {
    return (
      <OnboardingWizard
        initialExportPath={exportPath}
        suggestedExportPath={suggestedExportPath}
        onComplete={handleCompleteOnboarding}
        theme={theme}
        onToggleTheme={handleToggleTheme}
      />
    )
  }

  // 2. Once completed, show main application layout with navigation
  return (
    <UpdatesProvider>
      <AppLayout
        activeSection={activeSection}
        onSelectSection={setActiveSection}
        exportPath={exportPath}
        theme={theme}
        onToggleTheme={handleToggleTheme}
      >
        {activeSection === 'home' && (
          <HomeScreen
            exportPath={exportPath}
            onOpenSettings={() => setActiveSection('settings')}
            onOpenLibrary={handleOpenLibrary}
            initialFile={loadedFileFromLibrary}
            onInitialFileConsumed={() => setLoadedFileFromLibrary(null)}
            statuses={statuses}
          />
        )}

        {activeSection === 'files' && (
          <LibraryScreen
            activeTab={libraryTab}
            onTabChange={setLibraryTab}
            onLoadFileToHome={(file) => {
              setLoadedFileFromLibrary(file)
              setActiveSection('home')
            }}
          />
        )}

        {activeSection === 'settings' && (
          <SettingsScreen
            exportPath={exportPath}
            suggestedExportPath={suggestedExportPath}
            theme={theme}
            onUpdateTheme={handleUpdateTheme}
            onUpdateExportPath={handleUpdateExportPath}
            statuses={statuses}
            onUpdateStatuses={handleUpdateStatuses}
            priorities={priorities}
            onUpdatePriorities={handleUpdatePriorities}
            sources={sources}
            onUpdateSources={handleUpdateSources}
            mediums={mediums}
            onUpdateMediums={handleUpdateMediums}
            onResetAllDefaults={handleResetAllDefaults}
          />
        )}

        {activeSection === 'updates' && <UpdatesScreen />}
      </AppLayout>
    </UpdatesProvider>
  )
}

export default App
