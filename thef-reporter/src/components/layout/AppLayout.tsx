import React, { useState } from 'react'
import { AppSidebar, type NavSection } from './AppSidebar'
import { FolderCheck, Menu } from 'lucide-react'
import type { Theme } from '../../lib/theme'
import { UpdateBanner } from '../../features/updates/UpdateBanner'
import { useUpdates } from '../../features/updates/useUpdates'
import { updateProgressPercent } from '../../features/updates/format'
import type { UpdateStatusSummary } from '../../types/updates'

interface AppLayoutProps {
  activeSection: NavSection
  onSelectSection: (section: NavSection) => void
  exportPath: string
  theme: Theme
  onToggleTheme: () => void
  children: React.ReactNode
}

const sectionTitles: Record<NavSection, { title: string; subtitle: string }> = {
  home: {
    title: 'Importación y Procesamiento',
    subtitle: 'Convierte tus CSV comerciales en reportes Excel ejecutables',
  },
  files: {
    title: 'Biblioteca',
    subtitle: 'Fuentes CSV, reportes generados y apertura directa de archivos',
  },
  settings: {
    title: 'Configuración de Preferencias',
    subtitle: 'Ruta de salida y personalización de estatus, prioridades y orígenes',
  },
  updates: {
    title: 'Actualizaciones',
    subtitle: 'Versión instalada, comprobación y descarga de nuevas versiones',
  },
}

export const AppLayout: React.FC<AppLayoutProps> = ({
  activeSection,
  onSelectSection,
  exportPath,
  theme,
  onToggleTheme,
  children,
}) => {
  const [isSidebarCollapsed, setIsSidebarCollapsed] = useState(false)
  const [isMobileMenuOpen, setIsMobileMenuOpen] = useState(false)
  const currentInfo = sectionTitles[activeSection]
  const updates = useUpdates()

  const updateStatus: UpdateStatusSummary = {
    status: updates.status,
    installedVersion: updates.context?.currentVersion ?? '',
    availableVersion: updates.available?.version ?? null,
    progressPercent: updateProgressPercent(updates.progress),
  }

  const handleSelectSection = (section: NavSection) => {
    onSelectSection(section)
    setIsMobileMenuOpen(false)
  }

  return (
    <div className="flex h-screen w-full overflow-hidden bg-paper font-sans text-ink-900">
      <AppSidebar
        activeSection={activeSection}
        onSelectSection={handleSelectSection}
        isCollapsed={isSidebarCollapsed}
        onToggleCollapse={() => setIsSidebarCollapsed((prev) => !prev)}
        isMobileOpen={isMobileMenuOpen}
        onCloseMobile={() => setIsMobileMenuOpen(false)}
        theme={theme}
        onToggleTheme={onToggleTheme}
        updateStatus={updateStatus}
      />

      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <header className="flex h-16 shrink-0 items-center justify-between gap-3 border-b border-line bg-surface px-4 sm:gap-6 sm:px-6 lg:px-7">
          <div className="flex min-w-0 items-center gap-3">
            <button
              type="button"
              onClick={() => setIsMobileMenuOpen(true)}
              className="flex size-9 shrink-0 items-center justify-center rounded-lg border border-line bg-paper text-ink-700 transition-colors hover:bg-surface md:hidden"
              aria-label="Abrir menú de navegación"
            >
              <Menu className="size-4" />
            </button>
            <div className="min-w-0">
              <h1 className="truncate text-[15px] font-semibold tracking-[-0.01em] text-ink-900">
                {currentInfo.title}
              </h1>
              <p className="truncate text-xs text-ink-500">{currentInfo.subtitle}</p>
            </div>
          </div>

          <div className="hidden max-w-[46%] items-center gap-2.5 rounded-lg border border-line bg-paper px-3 py-1.5 sm:flex">
            <FolderCheck className="size-4 shrink-0 text-signal-600" strokeWidth={1.8} />
            <div className="min-w-0">
              <p className="text-[10px] font-medium leading-3 text-ink-500">Guardando en</p>
              <p
                className="truncate font-mono text-[11px] leading-4 text-ink-800"
                title={exportPath}
              >
                {exportPath || 'Sin carpeta configurada'}
              </p>
            </div>
          </div>
        </header>

        {activeSection !== 'updates' && (
          <UpdateBanner onOpenUpdates={() => handleSelectSection('updates')} />
        )}

        <main className="flex-1 overflow-y-auto">
          <div className="mx-auto w-full max-w-6xl px-4 py-5 sm:px-6 sm:py-6 lg:px-7 lg:py-7">
            {children}
          </div>
        </main>
      </div>
    </div>
  )
}
