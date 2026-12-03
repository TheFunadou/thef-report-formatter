import React, { useEffect, useState } from 'react'
import type { SourceFileItem } from '../../../types/sourceFiles'
import type { GeneratedReportItem, LibraryTab } from '../../../types/library'
import {
  listSourceFilesApi,
  registerSourceFileApi,
  updateSourceAliasApi,
  relinkSourceFileApi,
  deleteSourceFileApi,
  cleanMissingSourcesApi,
  clearSourceLibraryApi,
  pickCsvFilesDialog,
  validateCsvFileApi,
  listGeneratedReportsApi,
  deleteGeneratedReportApi,
  cleanMissingGeneratedReportsApi,
  clearGeneratedReportsApi,
  openSourceFileApi,
  openGeneratedReportApi,
  revealGeneratedReportInFolderApi,
} from '../../../lib/tauri'
import {
  AlertTriangle,
  CheckCircle2,
  FileSpreadsheet,
  FileText,
  FolderOpen,
  Loader2,
  Plus,
  RefreshCw,
  Search,
  Trash2,
  X,
} from 'lucide-react'
import { Button } from '../../../components/ui/button'
import { Badge } from '../../../components/ui/badge'
import { Input, Label } from '../../../components/ui/input'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '../../../components/ui/dialog'
import { ConfirmDialog } from '../../../components/ui/confirm-dialog'
import { cn } from '../../../lib/utils'
import { SourceFileCard } from './SourceFileCard'
import { GeneratedReportCard } from './GeneratedReportCard'

interface LibraryScreenProps {
  activeTab: LibraryTab
  onTabChange: (tab: LibraryTab) => void
  onLoadFileToHome?: (file: { path: string; name: string; size: number }) => void
}

type Feedback = { tone: 'error' | 'success' | 'info'; message: string }
type PendingRegister = { path: string; name: string }

function errorMessage(err: unknown, fallback: string): string {
  if (typeof err === 'string' && err.trim().length > 0) return err
  if (err instanceof Error && err.message.trim().length > 0) return err.message
  return fallback
}

function matchesQuery(query: string, values: Array<string | null | undefined>): boolean {
  if (!query) return true
  return values.some((value) => value?.toLocaleLowerCase('es-MX').includes(query))
}

export const LibraryScreen: React.FC<LibraryScreenProps> = ({
  activeTab,
  onTabChange,
  onLoadFileToHome,
}) => {
  const [sources, setSources] = useState<SourceFileItem[]>([])
  const [reports, setReports] = useState<GeneratedReportItem[]>([])
  const [searchQuery, setSearchQuery] = useState('')
  const [loading, setLoading] = useState(true)
  const [feedback, setFeedback] = useState<Feedback | null>(null)
  const [pendingRegister, setPendingRegister] = useState<PendingRegister | null>(null)
  const [aliasInput, setAliasInput] = useState('')
  const [editingSource, setEditingSource] = useState<SourceFileItem | null>(null)
  const [editAliasValue, setEditAliasValue] = useState('')
  const [pendingDeleteSource, setPendingDeleteSource] = useState<SourceFileItem | null>(null)
  const [pendingDeleteReport, setPendingDeleteReport] = useState<GeneratedReportItem | null>(null)
  const [confirmCleanMissing, setConfirmCleanMissing] = useState(false)
  const [confirmClear, setConfirmClear] = useState(false)

  const loadLibrary = async () => {
    setLoading(true)
    try {
      const [sourceItems, reportItems] = await Promise.all([
        listSourceFilesApi(),
        listGeneratedReportsApi(),
      ])
      setSources(sourceItems)
      setReports(reportItems)
    } catch (err) {
      console.warn('Error loading the local library:', err)
      setFeedback({
        tone: 'error',
        message: 'No se pudo leer la biblioteca local. Inténtalo de nuevo.',
      })
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    void loadLibrary()
  }, [])

  useEffect(() => {
    setSearchQuery('')
    setFeedback(null)
  }, [activeTab])

  const handleTabChange = (tab: LibraryTab) => {
    if (tab !== activeTab) onTabChange(tab)
  }

  const handleRegisterNewFile = async () => {
    setFeedback(null)
    const paths = await pickCsvFilesDialog(false)
    if (!paths || paths.length === 0) return

    const path = paths[0]
    try {
      const meta = await validateCsvFileApi(path)
      setPendingRegister({ path: meta.path, name: meta.fileName })
      setAliasInput('')
    } catch (err) {
      setFeedback({
        tone: 'error',
        message: errorMessage(err, 'Error al validar el archivo CSV.'),
      })
    }
  }

  const handleConfirmRegister = async (withAlias: boolean) => {
    if (!pendingRegister) return
    try {
      await registerSourceFileApi(
        pendingRegister.path,
        pendingRegister.name,
        withAlias && aliasInput.trim() ? aliasInput.trim() : undefined
      )
      setFeedback({
        tone: 'success',
        message: `«${pendingRegister.name}» se agregó a la biblioteca.`,
      })
      setPendingRegister(null)
      setAliasInput('')
      await loadLibrary()
    } catch (err) {
      setFeedback({
        tone: 'error',
        message: errorMessage(err, 'No se pudo registrar el archivo.'),
      })
    }
  }

  const handleOpenSource = async (file: SourceFileItem) => {
    try {
      await openSourceFileApi(file.id)
    } catch (err) {
      setFeedback({
        tone: 'error',
        message: errorMessage(err, 'No se pudo abrir el archivo CSV.'),
      })
    }
  }

  const handleLoadToHome = (file: SourceFileItem) => {
    onLoadFileToHome?.({
      path: file.sourceRoute,
      name: file.originalFileName,
      size: file.fileSize || 0,
    })
  }

  const handleStartEditAlias = (file: SourceFileItem) => {
    setEditingSource(file)
    setEditAliasValue(file.alias || '')
  }

  const handleSaveAlias = async () => {
    if (!editingSource) return
    const trimmed = editAliasValue.trim()
    try {
      await updateSourceAliasApi(
        editingSource.id,
        trimmed.length > 0 ? trimmed : undefined
      )
      setEditingSource(null)
      setFeedback({ tone: 'success', message: 'Alias actualizado.' })
      await loadLibrary()
    } catch (err) {
      setFeedback({
        tone: 'error',
        message: errorMessage(err, 'No se pudo actualizar el alias.'),
      })
    }
  }

  const handleRelink = async (file: SourceFileItem) => {
    const paths = await pickCsvFilesDialog(false)
    if (!paths || paths.length === 0) return

    const newPath = paths[0]
    try {
      await validateCsvFileApi(newPath)
      await relinkSourceFileApi(file.id, newPath)
      setFeedback({ tone: 'success', message: 'Archivo revinculado correctamente.' })
      await loadLibrary()
    } catch (err) {
      setFeedback({
        tone: 'error',
        message: errorMessage(err, 'No se pudo revincular el archivo.'),
      })
    }
  }

  const handleDeleteSource = async () => {
    if (!pendingDeleteSource) return
    try {
      await deleteSourceFileApi(pendingDeleteSource.id)
      setPendingDeleteSource(null)
      setFeedback({
        tone: 'success',
        message: 'Referencia eliminada. El CSV original no se modificó.',
      })
      await loadLibrary()
    } catch (err) {
      setFeedback({
        tone: 'error',
        message: errorMessage(err, 'No se pudo eliminar la referencia del catálogo.'),
      })
    }
  }

  const handleOpenReport = async (report: GeneratedReportItem) => {
    try {
      await openGeneratedReportApi(report.id)
    } catch (err) {
      setFeedback({
        tone: 'error',
        message: errorMessage(err, 'No se pudo abrir el reporte.'),
      })
    }
  }

  const handleRevealReport = async (report: GeneratedReportItem) => {
    try {
      await revealGeneratedReportInFolderApi(report.id)
    } catch (err) {
      setFeedback({
        tone: 'error',
        message: errorMessage(err, 'No se pudo mostrar el reporte en su carpeta.'),
      })
    }
  }

  const handleDeleteReport = async () => {
    if (!pendingDeleteReport) return
    try {
      await deleteGeneratedReportApi(pendingDeleteReport.id)
      setPendingDeleteReport(null)
      setFeedback({
        tone: 'success',
        message: 'Referencia eliminada. El reporte generado sigue en el disco.',
      })
      await loadLibrary()
    } catch (err) {
      setFeedback({
        tone: 'error',
        message: errorMessage(err, 'No se pudo eliminar la referencia del reporte.'),
      })
    }
  }

  const handleCleanMissing = async () => {
    const cleaningSources = activeTab === 'sources'
    try {
      const removed = cleaningSources
        ? await cleanMissingSourcesApi()
        : await cleanMissingGeneratedReportsApi()
      setConfirmCleanMissing(false)
      setFeedback({
        tone: 'success',
        message:
          removed > 0
            ? `${removed} referencia(s) eliminada(s). Los archivos en disco no se modificaron.`
            : 'No había referencias huérfanas.',
      })
      await loadLibrary()
    } catch (err) {
      setFeedback({
        tone: 'error',
        message: errorMessage(err, 'No se pudieron limpiar las referencias.'),
      })
    }
  }

  const handleClearLibrary = async () => {
    const clearingSources = activeTab === 'sources'
    try {
      if (clearingSources) {
        await clearSourceLibraryApi()
      } else {
        await clearGeneratedReportsApi()
      }
      setConfirmClear(false)
      setFeedback({
        tone: 'success',
        message: clearingSources
          ? 'Catálogo de fuentes vaciado. Los CSV siguen en el disco.'
          : 'Catálogo de reportes vaciado. Los archivos XLSX y PDF siguen en el disco.',
      })
      await loadLibrary()
    } catch (err) {
      setFeedback({
        tone: 'error',
        message: errorMessage(err, 'No se pudo vaciar el catálogo.'),
      })
    }
  }

  const query = searchQuery.trim().toLocaleLowerCase('es-MX')
  const filteredSources = sources.filter((file) =>
    matchesQuery(query, [file.alias, file.originalFileName, file.sourceRoute])
  )
  const filteredReports = reports.filter((report) =>
    matchesQuery(query, [
      report.reportFileName,
      report.sourceFileName,
      report.folder,
      report.reportRoute,
    ])
  )

  const missingSourceCount = sources.filter((file) => !file.isAvailable).length
  const missingReportCount = reports.filter((report) => !report.isAvailable).length
  const activeCount = activeTab === 'sources' ? sources.length : reports.length
  const missingCount = activeTab === 'sources' ? missingSourceCount : missingReportCount
  const visibleCount =
    activeTab === 'sources' ? filteredSources.length : filteredReports.length
  const itemNoun = activeTab === 'sources' ? 'fuente' : 'reporte'

  const cleanMissingTitle =
    activeTab === 'sources'
      ? 'Limpiar referencias huérfanas'
      : 'Limpiar reportes no encontrados'
  const cleanMissingDescription =
    activeTab === 'sources'
      ? `Se eliminarán ${missingSourceCount} referencia(s) cuyos archivos CSV ya no existen en el disco. Los archivos físicos no se tocan.`
      : `Se eliminarán ${missingReportCount} referencia(s) cuyos reportes ya no existen en el disco. Los archivos XLSX y PDF no se tocan.`
  const clearTitle =
    activeTab === 'sources' ? 'Vaciar catálogo de fuentes' : 'Vaciar catálogo de reportes'
  const clearDescription =
    activeTab === 'sources'
      ? 'Se eliminarán todas las referencias de CSV de la base de datos local.\n\nLos archivos CSV permanecen intactos en el disco.'
      : 'Se eliminarán todas las referencias de reportes generados.\n\nLos archivos XLSX y PDF permanecen intactos en el disco.'

  return (
    <div className="space-y-4">
      <div
        role="tablist"
        aria-label="Secciones de la biblioteca"
        className="flex flex-wrap gap-1 border-b border-line"
      >
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === 'sources'}
          onClick={() => handleTabChange('sources')}
          className={cn(
            '-mb-px inline-flex items-center gap-2 border-b-2 px-3 py-2 text-[13px] font-medium transition-colors',
            activeTab === 'sources'
              ? 'border-signal-600 text-ink-900'
              : 'border-transparent text-ink-500 hover:text-ink-800'
          )}
        >
          <FileSpreadsheet className="size-4" />
          Fuentes CSV
          <Badge tone={activeTab === 'sources' ? 'signal' : 'neutral'}>{sources.length}</Badge>
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === 'reports'}
          onClick={() => handleTabChange('reports')}
          className={cn(
            '-mb-px inline-flex items-center gap-2 border-b-2 px-3 py-2 text-[13px] font-medium transition-colors',
            activeTab === 'reports'
              ? 'border-signal-600 text-ink-900'
              : 'border-transparent text-ink-500 hover:text-ink-800'
          )}
        >
          <FileText className="size-4" />
          Reportes generados
          <Badge tone={activeTab === 'reports' ? 'signal' : 'neutral'}>{reports.length}</Badge>
        </button>
      </div>

      <div className="flex flex-col gap-3 xl:flex-row xl:items-center xl:justify-between">
        <div className="relative w-full xl:max-w-sm">
          <Search className="pointer-events-none absolute left-3 top-1/2 size-3.5 -translate-y-1/2 text-ink-500" />
          <Input
            type="text"
            value={searchQuery}
            onChange={(event) => setSearchQuery(event.target.value)}
            placeholder={
              activeTab === 'sources'
                ? 'Buscar por nombre, alias o ruta...'
                : 'Buscar por reporte, fuente o ruta...'
            }
            className="pl-9"
            aria-label={
              activeTab === 'sources' ? 'Buscar fuentes CSV' : 'Buscar reportes generados'
            }
          />
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {activeTab === 'sources' && (
            <Button variant="primary" onClick={handleRegisterNewFile}>
              <Plus />
              Registrar CSV
            </Button>
          )}
          <Button
            variant="secondary"
            onClick={() => {
              if (missingCount === 0) {
                setFeedback({
                  tone: 'info',
                  message:
                    activeTab === 'sources'
                      ? 'Todos los archivos registrados están disponibles en el disco.'
                      : 'Todos los reportes registrados están disponibles en el disco.',
                })
                return
              }
              setConfirmCleanMissing(true)
            }}
            title="Eliminar referencias de archivos que ya no existen físicamente"
          >
            <RefreshCw />
            Limpiar no encontrados
          </Button>
          {activeCount > 0 && (
            <Button
              variant="danger"
              onClick={() => setConfirmClear(true)}
              title="Vaciar todo el catálogo"
            >
              <Trash2 />
              Vaciar catálogo
            </Button>
          )}
        </div>
      </div>

      {feedback && (
        <div
          role="status"
          className={
            feedback.tone === 'error'
              ? 'flex items-start justify-between gap-3 rounded-lg border border-red-200 bg-red-50 p-3 text-xs text-red-800'
              : feedback.tone === 'success'
                ? 'flex items-start justify-between gap-3 rounded-lg border border-signal-200 bg-signal-50 p-3 text-xs text-signal-700'
                : 'flex items-start justify-between gap-3 rounded-lg border border-line bg-surface p-3 text-xs text-ink-700'
          }
        >
          <span className="flex items-start gap-2">
            {feedback.tone === 'error' ? (
              <AlertTriangle className="mt-0.5 size-3.5 shrink-0" />
            ) : (
              <CheckCircle2 className="mt-0.5 size-3.5 shrink-0" />
            )}
            <span className="leading-5">{feedback.message}</span>
          </span>
          <button
            type="button"
            onClick={() => setFeedback(null)}
            className="rounded p-0.5 opacity-60 transition-opacity hover:opacity-100"
            aria-label="Cerrar aviso"
          >
            <X className="size-3.5" />
          </button>
        </div>
      )}

      <div className="flex flex-wrap items-center justify-between gap-2 px-0.5">
        <p className="text-[11px] leading-4 text-ink-500">
          {activeTab === 'sources'
            ? 'Solo metadatos y rutas; los CSV no se copian a la base de datos.'
            : 'Solo referencias locales; los reportes no se copian a la base de datos.'}
        </p>
        <p className="tnum text-[11px] text-ink-500">
          {`${visibleCount} de ${activeCount} ${
            activeCount === 1
              ? itemNoun
              : activeTab === 'sources'
                ? 'fuentes'
                : 'reportes'
          }`}
        </p>
      </div>

      {loading && sources.length === 0 && reports.length === 0 ? (
        <div className="flex items-center justify-center gap-2 rounded-xl border border-line bg-surface px-4 py-14 text-xs text-ink-500">
          <Loader2 className="size-4 animate-spin" />
          Cargando biblioteca…
        </div>
      ) : activeTab === 'sources' ? (
        filteredSources.length > 0 ? (
          <div className="grid min-w-0 grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
            {filteredSources.map((file) => (
              <SourceFileCard
                key={file.id}
                file={file}
                onOpen={handleOpenSource}
                onLoadToHome={onLoadFileToHome ? handleLoadToHome : undefined}
                onRelink={handleRelink}
                onEditAlias={handleStartEditAlias}
                onDelete={setPendingDeleteSource}
              />
            ))}
          </div>
        ) : (
          <div className="rounded-xl border border-dashed border-line bg-surface px-4 py-14 text-center">
            <FolderOpen className="mx-auto mb-2 size-7 text-ink-500/40" />
            <p className="text-[13px] font-medium text-ink-700">
              {query ? 'Sin resultados para tu búsqueda' : 'No hay fuentes CSV registradas'}
            </p>
            <p className="mx-auto mt-1 max-w-md text-[11px] leading-4 text-ink-500">
              {query
                ? 'Cambia la búsqueda o revisa la otra pestaña de la biblioteca.'
                : 'Registra un CSV para conservar su ruta y metadatos entre sesiones.'}
            </p>
          </div>
        )
      ) : filteredReports.length > 0 ? (
        <div className="grid min-w-0 grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
          {filteredReports.map((report) => (
            <GeneratedReportCard
              key={report.id}
              report={report}
              onOpen={handleOpenReport}
              onReveal={handleRevealReport}
              onDelete={setPendingDeleteReport}
            />
          ))}
        </div>
      ) : (
        <div className="rounded-xl border border-dashed border-line bg-surface px-4 py-14 text-center">
          <FileText className="mx-auto mb-2 size-7 text-ink-500/40" />
          <p className="text-[13px] font-medium text-ink-700">
            {query ? 'Sin resultados para tu búsqueda' : 'Aún no hay reportes generados'}
          </p>
          <p className="mx-auto mt-1 max-w-md text-[11px] leading-4 text-ink-500">
            {query
              ? 'Cambia la búsqueda o revisa la otra pestaña de la biblioteca.'
              : 'Genera un reporte desde Inicio y aparecerá aquí con sus datos principales.'}
          </p>
        </div>
      )}

      {/* Register source dialog */}
      <Dialog
        open={pendingRegister !== null}
        onOpenChange={(open) => {
          if (!open) setPendingRegister(null)
        }}
      >
        <DialogContent size="sm">
          <DialogHeader>
            <DialogTitle>Registrar fuente</DialogTitle>
            <DialogDescription>
              {pendingRegister?.name} se guardará en la biblioteca local con su ruta actual.
            </DialogDescription>
          </DialogHeader>
          <div className="space-y-2 px-5 py-4">
            <Label htmlFor="source-alias">Alias (opcional)</Label>
            <Input
              id="source-alias"
              autoFocus
              value={aliasInput}
              onChange={(event) => setAliasInput(event.target.value)}
              placeholder="ej. Leads noviembre"
              onKeyDown={(event) => {
                if (event.key === 'Enter') void handleConfirmRegister(true)
              }}
            />
            <p className="text-[11px] leading-4 text-ink-500">
              Un alias facilita encontrarla después. Puedes cambiarlo desde la tarjeta.
            </p>
          </div>
          <DialogFooter className="justify-end">
            <Button variant="ghost" onClick={() => void handleConfirmRegister(false)}>
              Registrar sin alias
            </Button>
            <Button variant="primary" onClick={() => void handleConfirmRegister(true)}>
              Guardar
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      {/* Edit alias dialog */}
      <Dialog
        open={editingSource !== null}
        onOpenChange={(open) => {
          if (!open) setEditingSource(null)
        }}
      >
        <DialogContent size="sm">
          <DialogHeader>
            <DialogTitle>Editar alias</DialogTitle>
            <DialogDescription>
              {editingSource?.originalFileName} conserva su ruta; solo cambia la etiqueta
              de la biblioteca.
            </DialogDescription>
          </DialogHeader>
          <div className="space-y-2 px-5 py-4">
            <Label htmlFor="edit-source-alias">Alias</Label>
            <Input
              id="edit-source-alias"
              autoFocus
              value={editAliasValue}
              onChange={(event) => setEditAliasValue(event.target.value)}
              placeholder="Escribe un alias..."
              onKeyDown={(event) => {
                if (event.key === 'Enter') void handleSaveAlias()
              }}
            />
          </div>
          <DialogFooter className="justify-end">
            <Button variant="ghost" onClick={() => setEditingSource(null)}>
              Cancelar
            </Button>
            <Button variant="primary" onClick={() => void handleSaveAlias()}>
              Guardar
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <ConfirmDialog
        open={pendingDeleteSource !== null}
        title="Eliminar referencia"
        description={`Se quitará «${pendingDeleteSource?.alias || pendingDeleteSource?.originalFileName || ''}» del catálogo.\n\nEl archivo CSV original en tu disco no se elimina.`}
        confirmLabel="Eliminar referencia"
        onConfirm={handleDeleteSource}
        onCancel={() => setPendingDeleteSource(null)}
      />

      <ConfirmDialog
        open={pendingDeleteReport !== null}
        title="Eliminar referencia del reporte"
        description={`Se quitará «${pendingDeleteReport?.reportFileName || ''}» de la biblioteca.\n\nEl archivo generado permanece en el disco.`}
        confirmLabel="Eliminar referencia"
        onConfirm={handleDeleteReport}
        onCancel={() => setPendingDeleteReport(null)}
      />

      <ConfirmDialog
        open={confirmCleanMissing}
        title={cleanMissingTitle}
        description={cleanMissingDescription}
        confirmLabel="Limpiar referencias"
        tone="primary"
        onConfirm={handleCleanMissing}
        onCancel={() => setConfirmCleanMissing(false)}
      />

      <ConfirmDialog
        open={confirmClear}
        title={clearTitle}
        description={clearDescription}
        confirmLabel="Vaciar catálogo"
        onConfirm={handleClearLibrary}
        onCancel={() => setConfirmClear(false)}
      />
    </div>
  )
}
