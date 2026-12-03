import React, { useState } from 'react'
import type { DimensionCategory } from '../../../types/dimensions'
import {
  DEFAULT_STATUS_CATEGORIES,
  DEFAULT_PRIORITY_CATEGORIES,
  DEFAULT_SOURCE_CATEGORIES,
  DEFAULT_MEDIUM_CATEGORIES,
} from '../../../constants/defaultDimensions'
import { StepDimensionEditor } from '../../onboarding/components/StepDimensionEditor'
import {
  FolderCheck,
  Folder,
  RotateCcw,
  AlertTriangle,
  CheckCircle2,
  Sun,
  Moon,
  Check,
} from 'lucide-react'
import { pickFolderDialog, validateExportFolderApi } from '../../../lib/tauri'
import { isCustomExportPath } from '../../../lib/paths'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '../../../components/ui/tabs'
import { Button } from '../../../components/ui/button'
import { Card } from '../../../components/ui/card'
import { Badge } from '../../../components/ui/badge'
import { ConfirmDialog } from '../../../components/ui/confirm-dialog'
import type { Theme } from '../../../lib/theme'
import { cn } from '../../../lib/utils'

interface SettingsScreenProps {
  exportPath: string
  suggestedExportPath: string
  theme: Theme
  onUpdateTheme: (theme: Theme) => void
  onUpdateExportPath: (path: string) => void
  statuses: DimensionCategory[]
  onUpdateStatuses: (updated: DimensionCategory[]) => void
  priorities: DimensionCategory[]
  onUpdatePriorities: (updated: DimensionCategory[]) => void
  sources: DimensionCategory[]
  onUpdateSources: (updated: DimensionCategory[]) => void
  mediums: DimensionCategory[]
  onUpdateMediums: (updated: DimensionCategory[]) => void
  onResetAllDefaults: () => void
}

type FolderState = { tone: 'idle' | 'error' | 'success'; message: string }

export const SettingsScreen: React.FC<SettingsScreenProps> = ({
  exportPath,
  suggestedExportPath,
  theme,
  onUpdateTheme,
  onUpdateExportPath,
  statuses,
  onUpdateStatuses,
  priorities,
  onUpdatePriorities,
  sources,
  onUpdateSources,
  mediums,
  onUpdateMediums,
  onResetAllDefaults,
}) => {
  const [folderState, setFolderState] = useState<FolderState>({ tone: 'idle', message: '' })
  const [picking, setPicking] = useState(false)
  const [resetting, setResetting] = useState(false)
  const [confirmReset, setConfirmReset] = useState(false)

  const canReset = isCustomExportPath(exportPath, suggestedExportPath)

  const handleChangeFolder = async () => {
    setPicking(true)
    setFolderState({ tone: 'idle', message: '' })
    try {
      const path = await pickFolderDialog(exportPath || undefined)
      if (!path) return

      try {
        await validateExportFolderApi(path)
      } catch (err) {
        setFolderState({
          tone: 'error',
          message:
            typeof err === 'string'
              ? err
              : 'La carpeta elegida no tiene permisos de escritura. Elige otra.',
        })
        return
      }

      onUpdateExportPath(path)
      setFolderState({
        tone: 'success',
        message: 'Carpeta actualizada. Los próximos reportes se guardarán aquí.',
      })
    } finally {
      setPicking(false)
    }
  }

  const handleResetFolder = async () => {
    if (!suggestedExportPath) return

    setResetting(true)
    setFolderState({ tone: 'idle', message: '' })
    try {
      await validateExportFolderApi(suggestedExportPath)
      onUpdateExportPath(suggestedExportPath)
      setFolderState({
        tone: 'success',
        message: 'Ruta restablecida a la carpeta predeterminada.',
      })
    } catch (err) {
      setFolderState({
        tone: 'error',
        message:
          typeof err === 'string'
            ? err
            : 'No se pudo restablecer la carpeta predeterminada. Revisa que exista y permita escribir archivos.',
      })
    } finally {
      setResetting(false)
    }
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 className="text-[15px] font-semibold tracking-[-0.01em] text-ink-900">
            Preferencias del espacio de trabajo
          </h2>
          <p className="mt-0.5 text-xs text-ink-500">
            Ajusta dónde se guardan los reportes y cómo se leen tus dimensiones comerciales.
          </p>
        </div>
        <Button variant="secondary" size="sm" onClick={() => setConfirmReset(true)}>
          <RotateCcw />
          Restablecer todo a fábrica
        </Button>
      </div>

      <Tabs defaultValue="folder">
        <TabsList className="overflow-x-auto">
          <TabsTrigger value="folder">Ruta de exportación</TabsTrigger>
          <TabsTrigger value="appearance">Apariencia</TabsTrigger>
          <TabsTrigger value="status">
            Estatus
            <span className="tnum rounded bg-ink-900/[0.06] px-1 text-[10px] text-ink-500">
              {statuses.length}
            </span>
          </TabsTrigger>
          <TabsTrigger value="priority">
            Prioridades
            <span className="tnum rounded bg-ink-900/[0.06] px-1 text-[10px] text-ink-500">
              {priorities.length}
            </span>
          </TabsTrigger>
          <TabsTrigger value="source">
            Orígenes
            <span className="tnum rounded bg-ink-900/[0.06] px-1 text-[10px] text-ink-500">
              {sources.length}
            </span>
          </TabsTrigger>
          <TabsTrigger value="medium">
            Medios
            <span className="tnum rounded bg-ink-900/[0.06] px-1 text-[10px] text-ink-500">
              {mediums.length}
            </span>
          </TabsTrigger>
        </TabsList>

        <TabsContent value="folder">
          <Card className="max-w-3xl">
            <div className="flex items-start gap-3 border-b border-line p-5">
              <span className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-signal-50 text-signal-700">
                <FolderCheck className="size-5" strokeWidth={1.8} />
              </span>
              <div className="min-w-0">
                <div className="flex flex-wrap items-center gap-2">
                  <h3 className="text-[13px] font-semibold text-ink-900">
                    Carpeta predeterminada de salida de reportes
                  </h3>
                  <Badge tone="neutral">Sugerida desde Documentos</Badge>
                </div>
                <p className="mt-0.5 text-xs leading-5 text-ink-500">
                  Se sugiere la carpeta de Documentos de tu equipo. Puedes cambiarla con el
                  explorador del sistema; nunca escribas la ruta a mano.
                </p>
              </div>
            </div>

            <div className="space-y-4 p-5">
              <div>
                <span className="mb-1.5 block text-xs font-medium text-ink-700">Ruta activa</span>
                <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
                  <div className="flex min-w-0 flex-1 items-center gap-2 rounded-lg border border-line bg-paper px-3 py-2">
                    <Folder className="size-4 shrink-0 text-ink-500" />
                    <span
                      className="truncate font-mono text-[11px] text-ink-700"
                      title={exportPath}
                    >
                      {exportPath || 'Sin carpeta configurada'}
                    </span>
                  </div>
                  <div className="flex flex-wrap items-center gap-2">
                    <Button
                      variant="primary"
                      onClick={handleChangeFolder}
                      disabled={picking || resetting}
                      className="shrink-0"
                    >
                      <Folder />
                      {picking ? 'Abriendo…' : 'Seleccionar carpeta'}
                    </Button>
                    {canReset && (
                      <Button
                        variant="ghost"
                        onClick={handleResetFolder}
                        disabled={picking || resetting}
                        className="shrink-0"
                        title={`Volver a ${suggestedExportPath}`}
                      >
                        <RotateCcw />
                        {resetting ? 'Restableciendo…' : 'Restablecer ruta'}
                      </Button>
                    )}
                  </div>
                </div>
              </div>

              {folderState.tone !== 'idle' && (
                <div
                  className={
                    folderState.tone === 'error'
                      ? 'flex items-start gap-2 rounded-lg border border-red-200 bg-red-50 p-2.5 text-[11px] leading-4 text-red-800'
                      : 'flex items-start gap-2 rounded-lg border border-signal-200 bg-signal-50 p-2.5 text-[11px] leading-4 text-signal-700'
                  }
                >
                  {folderState.tone === 'error' ? (
                    <AlertTriangle className="mt-0.5 size-3.5 shrink-0" />
                  ) : (
                    <CheckCircle2 className="mt-0.5 size-3.5 shrink-0" />
                  )}
                  {folderState.message}
                </div>
              )}

              <div className="rounded-lg border border-line bg-paper/60 p-3">
                <p className="text-[11px] font-medium text-ink-700">Cómo se valida</p>
                <p className="mt-0.5 text-[11px] leading-4 text-ink-500">
                  Antes de guardar, la app comprueba que la carpeta exista, sea un directorio y
                  permita crear archivos. Si algo falla, se muestra el motivo y no se cambia la
                  ruta activa.
                </p>
              </div>
            </div>
          </Card>
        </TabsContent>

        <TabsContent value="appearance">
          <Card className="max-w-3xl">
            <div className="flex items-start gap-3 border-b border-line p-5">
              <span className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-signal-50 text-signal-700">
                <Sun className="size-5" strokeWidth={1.8} />
              </span>
              <div className="min-w-0">
                <h3 className="text-[13px] font-semibold text-ink-900">Apariencia</h3>
                <p className="mt-0.5 text-xs leading-5 text-ink-500">
                  Elige cómo se ve la aplicación en este equipo. La preferencia se guarda y se
                  aplica la próxima vez que la abras.
                </p>
              </div>
            </div>

            <div className="p-5">
              <div
                role="radiogroup"
                aria-label="Tema de la aplicación"
                className="grid grid-cols-1 gap-2 sm:grid-cols-2"
              >
                {(
                  [
                    {
                      id: 'light' as Theme,
                      label: 'Claro',
                      description: 'Fondo de papel y texto tinta, ideal para oficina.',
                      icon: Sun,
                    },
                    {
                      id: 'dark' as Theme,
                      label: 'Oscuro',
                      description: 'Fondo profundo con contraste suave para poca luz.',
                      icon: Moon,
                    },
                  ] as const
                ).map((option) => {
                  const Icon = option.icon
                  const isActive = theme === option.id
                  return (
                    <button
                      key={option.id}
                      type="button"
                      role="radio"
                      aria-checked={isActive}
                      onClick={() => onUpdateTheme(option.id)}
                      className={cn(
                        'flex items-start gap-3 rounded-lg border p-3 text-left transition-colors',
                        isActive
                          ? 'border-signal-600 bg-signal-50/70'
                          : 'border-line hover:border-line-strong hover:bg-paper/60'
                      )}
                    >
                      <span
                        className={cn(
                          'mt-0.5 flex size-8 shrink-0 items-center justify-center rounded-md',
                          isActive ? 'bg-signal-600 text-white' : 'bg-paper text-ink-500'
                        )}
                      >
                        <Icon className="size-4" strokeWidth={1.9} />
                      </span>
                      <span className="min-w-0 flex-1">
                        <span className="flex items-center gap-1.5">
                          <span
                            className={cn(
                              'block text-[13px] font-semibold leading-tight',
                              isActive ? 'text-signal-700' : 'text-ink-800'
                            )}
                          >
                            {option.label}
                          </span>
                          {isActive && <Check className="size-3.5 text-signal-700" />}
                        </span>
                        <span className="mt-0.5 block text-[11px] leading-4 text-ink-500">
                          {option.description}
                        </span>
                      </span>
                    </button>
                  )
                })}
              </div>

              <div className="mt-4 rounded-lg border border-line bg-paper/60 p-3">
                <p className="text-[11px] font-medium text-ink-700">Reportes siempre en claro</p>
                <p className="mt-0.5 text-[11px] leading-4 text-ink-500">
                  El tema solo cambia la aplicación. Los libros de Excel y los PDF se generan con
                  fondo claro para conservar la legibilidad al imprimir.
                </p>
              </div>
            </div>
          </Card>
        </TabsContent>

        <TabsContent value="status">
          <StepDimensionEditor
            title="Estatus comerciales"
            description="Edita, elimina o agrega estatus según los usados en tu CRM. Recuerda marcar cuáles representan una venta realizada."
            dimension="status"
            categories={statuses}
            onChangeCategories={onUpdateStatuses}
            onResetDefaults={() => onUpdateStatuses(DEFAULT_STATUS_CATEGORIES)}
            supportsConversion={true}
          />
        </TabsContent>

        <TabsContent value="priority">
          <StepDimensionEditor
            title="Niveles de prioridad"
            description="Personaliza los niveles de prioridad de tus prospectos."
            dimension="priority"
            categories={priorities}
            onChangeCategories={onUpdatePriorities}
            onResetDefaults={() => onUpdatePriorities(DEFAULT_PRIORITY_CATEGORIES)}
          />
        </TabsContent>

        <TabsContent value="source">
          <StepDimensionEditor
            title="Plataformas de origen"
            description="Ajusta las plataformas y canales donde se originan tus prospectos."
            dimension="source"
            categories={sources}
            onChangeCategories={onUpdateSources}
            onResetDefaults={() => onUpdateSources(DEFAULT_SOURCE_CATEGORIES)}
          />
        </TabsContent>

        <TabsContent value="medium">
          <StepDimensionEditor
            title="Medios de captación"
            description="Ajusta los tipos o medios comerciales de captación."
            dimension="medium"
            categories={mediums}
            onChangeCategories={onUpdateMediums}
            onResetDefaults={() => onUpdateMediums(DEFAULT_MEDIUM_CATEGORIES)}
          />
        </TabsContent>
      </Tabs>

      <ConfirmDialog
        open={confirmReset}
        title="Restablecer dimensiones"
        description={
          'Se restaurarán estatus, prioridades, orígenes y medios a los valores de fábrica.\n\nTus categorías personalizadas se perderán en las cuatro dimensiones.'
        }
        confirmLabel="Restablecer todo"
        onConfirm={() => {
          onResetAllDefaults()
          setConfirmReset(false)
        }}
        onCancel={() => setConfirmReset(false)}
      />
    </div>
  )
}
