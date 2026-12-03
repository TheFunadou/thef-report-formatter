import React, { useEffect, useMemo, useRef, useState } from 'react'
import {
  UploadCloud,
  FileText,
  Trash2,
  Play,
  FileCheck,
  FolderOpen,
  AlertTriangle,
  X,
  Eye,
  BroomSparkles,
  ArrowRight,
  FolderTree,
  Loader2,
  ExternalLink,
  FileSpreadsheet,
  Library,
} from 'lucide-react'
import type { SelectedCsvFile } from '../../../types/csv'
import type { DimensionCategory } from '../../../types/dimensions'
import type { LibraryTab } from '../../../types/library'
import {
  DEFAULT_CLEANING_RULES,
  describeCleaningRules,
  type CleaningRules,
} from '../../../types/cleaning'
import {
  ensureReportExtension,
  reportFormatLabel,
  toExportReportError,
  type BatchItemState,
  type ExportReportError,
  type ExportReportResult,
  type ReportFormat,
} from '../../../types/report'
import {
  exportReportApi,
  openReportFileApi,
  pickCsvFilesDialog,
  pickFolderDialog,
  revealReportInFolderApi,
  subscribeToFileDropApi,
  validateCsvFileApi,
} from '../../../lib/tauri'
import { csvStem, runBatchExport } from '../../report-export/batch'
import { BatchExportPanel } from '../../report-export/components/BatchExportPanel'
import { CsvPreviewModal } from './CsvPreviewModal'
import { CleaningConfigModal } from '../../data-cleaning/components/CleaningConfigModal'
import { OverwriteDialog } from '../../report-export/components/OverwriteDialog'
import { Button } from '../../../components/ui/button'
import { Badge } from '../../../components/ui/badge'
import { Input, Label } from '../../../components/ui/input'
import { cn } from '../../../lib/utils'

interface HomeScreenProps {
  exportPath: string
  onOpenSettings: () => void
  onOpenLibrary?: (tab?: LibraryTab) => void
  statuses?: DimensionCategory[]
  initialFile?: {
    path: string
    name: string
    size: number
  } | null
  onInitialFileConsumed?: () => void
}

export const HomeScreen: React.FC<HomeScreenProps> = ({
  exportPath,
  onOpenSettings,
  onOpenLibrary,
  statuses = [],
  initialFile,
  onInitialFileConsumed,
}) => {
  const [selectedFiles, setSelectedFiles] = useState<SelectedCsvFile[]>(() => {
    if (initialFile) {
      return [
        {
          id: `file-${Date.now()}`,
          path: initialFile.path,
          name: initialFile.name,
          size: initialFile.size,
        },
      ]
    }
    return []
  })
  const [outputFileName, setOutputFileName] = useState('reporte_crm_clientes')
  const [reportTitle, setReportTitle] = useState('')
  const [format, setFormat] = useState<ReportFormat>('xlsx')
  const [customExportPath, setCustomExportPath] = useState(exportPath)
  const [isDragging, setIsDragging] = useState(false)
  const [errorMessage, setErrorMessage] = useState<string | null>(null)
  const [isExporting, setIsExporting] = useState(false)
  const [exportResult, setExportResult] = useState<ExportReportResult | null>(null)
  const [exportError, setExportError] = useState<ExportReportError | null>(null)
  const [batchItems, setBatchItems] = useState<BatchItemState[]>([])
  const [overwritePrompt, setOverwritePrompt] = useState<{
    fileName: string
    suggestedName: string
  } | null>(null)
  const [openerError, setOpenerError] = useState<string | null>(null)

  const [previewTargetFile, setPreviewTargetFile] = useState<SelectedCsvFile | null>(null)
  const [cleaningTargetFile, setCleaningTargetFile] = useState<SelectedCsvFile | null>(null)
  const [rulesByFile, setRulesByFile] = useState<Record<string, CleaningRules>>({})

  const isExportingRef = useRef(isExporting)
  const dropHandlerRef = useRef<(paths: string[]) => void>(() => {})
  const outputNameTouchedRef = useRef(false)

  useEffect(() => {
    isExportingRef.current = isExporting
  }, [isExporting])

  useEffect(() => {
    setCustomExportPath(exportPath)
  }, [exportPath])

  useEffect(() => {
    if (initialFile) onInitialFileConsumed?.()
  }, [initialFile, onInitialFileConsumed])

  const rulesFor = (file?: SelectedCsvFile) =>
    file ? rulesByFile[file.path] ?? DEFAULT_CLEANING_RULES : DEFAULT_CLEANING_RULES

  const resetExportState = () => {
    setExportResult(null)
    setExportError(null)
    setBatchItems([])
    setOverwritePrompt(null)
    setOpenerError(null)
  }

  const configuredFilesCount = useMemo(
    () =>
      Object.values(rulesByFile).filter((rules) => describeCleaningRules(rules).length > 0)
        .length,
    [rulesByFile]
  )

  const processAndAddFilePaths = async (paths: string[]) => {
    if (isExporting) return
    setErrorMessage(null)
    resetExportState()

    const csvPaths = paths.filter((path) => /\.csv$/i.test(path))
    const rejectedCount = paths.length - csvPaths.length
    const validatedFiles: SelectedCsvFile[] = []
    const validationErrors: string[] = []

    for (const path of csvPaths) {
      try {
        const meta = await validateCsvFileApi(path)
        validatedFiles.push({
          id: `file-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
          path: meta.path,
          name: meta.fileName,
          size: meta.fileSize,
        })
      } catch (err: unknown) {
        validationErrors.push(
          typeof err === 'string'
            ? err
            : err instanceof Error
              ? err.message
              : 'Error al validar el archivo CSV.'
        )
      }
    }

    if (validatedFiles.length === 0) {
      if (validationErrors.length > 0) {
        setErrorMessage(validationErrors[0])
      } else if (rejectedCount > 0) {
        setErrorMessage(
          'Solo se pueden cargar archivos con extensión .csv. Arrastra o selecciona uno o varios CSV.'
        )
      }
      return
    }

    setSelectedFiles((prev) => {
      const existingPaths = new Set(prev.map((file) => file.path))
      return [...prev, ...validatedFiles.filter((file) => !existingPaths.has(file.path))]
    })

    if (validationErrors.length > 0) {
      setErrorMessage(validationErrors[0])
    } else if (rejectedCount > 0) {
      setErrorMessage(
        `Se ignoraron ${rejectedCount} archivo${rejectedCount === 1 ? '' : 's'} que no ${
          rejectedCount === 1 ? 'es' : 'son'
        } CSV. Solo se cargaron los archivos .csv.`
      )
    }
  }

  useEffect(() => {
    dropHandlerRef.current = (paths) => {
      void processAndAddFilePaths(paths)
    }
  })

  useEffect(() => {
    let disposed = false
    let unsubscribe: (() => void) | undefined

    void subscribeToFileDropApi((event) => {
      if (event.type === 'enter' || event.type === 'over') {
        if (!isExportingRef.current) setIsDragging(true)
        return
      }

      if (event.type === 'leave') {
        setIsDragging(false)
        return
      }

      setIsDragging(false)
      if (!isExportingRef.current) dropHandlerRef.current(event.paths)
    }).then((stop) => {
      if (disposed) stop()
      else unsubscribe = stop
    })

    return () => {
      disposed = true
      unsubscribe?.()
    }
  }, [])

  useEffect(() => {
    if (outputNameTouchedRef.current) return
    if (selectedFiles.length === 1) {
      setOutputFileName(`reporte_${csvStem(selectedFiles[0].name)}`)
    } else if (selectedFiles.length > 1) {
      setOutputFileName('reporte')
    }
  }, [selectedFiles])

  const handlePickFiles = async () => {
    if (isExporting) return
    const paths = await pickCsvFilesDialog(true)
    if (paths && paths.length > 0) {
      await processAndAddFilePaths(paths)
    }
  }

  const handleDrop = async (e: React.DragEvent) => {
    e.preventDefault()
    setIsDragging(false)
    if (isExporting) return

    const files = Array.from(e.dataTransfer.files)
    if (files.length > 0) {
      const paths = files.map((file) => {
        const candidate = file as File & { path?: string }
        return candidate.path || candidate.name
      })
      await processAndAddFilePaths(paths)
    }
  }

  const handlePickExportFolder = async () => {
    if (isExporting) return
    const folder = await pickFolderDialog(customExportPath)
    if (folder) setCustomExportPath(folder)
  }

  const handleUseDefaultFolder = () => {
    if (isExporting) return
    setCustomExportPath(exportPath)
  }

  const handleRemoveFile = (id: string) => {
    if (isExporting) return
    resetExportState()
    const target = selectedFiles.find((file) => file.id === id)
    setSelectedFiles((prev) => prev.filter((file) => file.id !== id))
    if (target) {
      setRulesByFile((prev) => {
        const next = { ...prev }
        delete next[target.path]
        return next
      })
    }
  }

  const handleClearAll = () => {
    if (isExporting) return
    setSelectedFiles([])
    setRulesByFile({})
    setErrorMessage(null)
    resetExportState()
  }

  const formatFileSize = (bytes: number) => {
    if (bytes < 1024) return `${bytes} B`
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
  }

  const canProcess =
    !isExporting &&
    selectedFiles.length > 0 &&
    (selectedFiles.length > 1 ||
      (outputFileName.trim().length > 0 && customExportPath.trim().length > 0))

  const primaryFile = selectedFiles[0]
  const primaryRules = rulesFor(primaryFile)
  const primaryRulesSummary = describeCleaningRules(primaryRules)

  const runExport = async (overwrite: boolean, nameOverride?: string) => {
    if (!primaryFile || isExporting || selectedFiles.length !== 1) return

    const folder = customExportPath.trim()
    if (!folder) {
      setExportError({
        code: 'folderNotWritable',
        message: 'Escribe o elige la carpeta de esta exportación antes de continuar.',
      })
      return
    }

    const requestedName = nameOverride ?? outputFileName
    resetExportState()
    setIsExporting(true)

    try {
      const result = await exportReportApi({
        path: primaryFile.path,
        rules: primaryRules,
        outputName: requestedName,
        reportTitle,
        outputFolder: folder,
        overwrite,
        format,
      })
      setExportResult(result)
      setOutputFileName(result.fileName.replace(/\.(xlsx|pdf)$/i, ''))
    } catch (error) {
      const parsed = toExportReportError(error)
      if (parsed.code === 'fileExists' && parsed.suggestedName) {
        setOverwritePrompt({
          fileName: ensureReportExtension(requestedName, format),
          suggestedName: parsed.suggestedName,
        })
      } else {
        setExportError(parsed)
      }
    } finally {
      setIsExporting(false)
    }
  }

  const runBatch = async () => {
    if (isExporting || selectedFiles.length < 2) return

    resetExportState()
    setIsExporting(true)
    const files = [...selectedFiles]
    const baseName = outputFileName
    const rulesSnapshot = new Map(files.map((file) => [file.path, rulesFor(file)]))

    try {
      const outcome = await runBatchExport({
        files,
        baseName,
        reportTitle,
        format,
        rulesFor: (file) => rulesSnapshot.get(file.path) ?? DEFAULT_CLEANING_RULES,
        exportFile: exportReportApi,
        onProgress: setBatchItems,
      })
      setBatchItems(outcome.items)
    } catch (error) {
      setExportError(toExportReportError(error))
    } finally {
      setIsExporting(false)
    }
  }

  const handleProcess = () => {
    if (selectedFiles.length === 1) {
      void runExport(false)
    } else if (selectedFiles.length > 1) {
      void runBatch()
    }
  }

  const handleOpenFile = async (filePath?: string) => {
    const target = filePath ?? exportResult?.filePath
    if (!target) return
    setOpenerError(null)
    try {
      await openReportFileApi(target)
    } catch (error) {
      setOpenerError(messageFromUnknown(error))
    }
  }

  const handleRevealInFolder = async (filePath?: string) => {
    const target = filePath ?? exportResult?.filePath
    if (!target) return
    setOpenerError(null)
    try {
      await revealReportInFolderApi(target)
    } catch (error) {
      setOpenerError(messageFromUnknown(error))
    }
  }

  const applyRules = (file: SelectedCsvFile, rules: CleaningRules) => {
    resetExportState()
    setRulesByFile((prev) => {
      const next = { ...prev }
      if (describeCleaningRules(rules).length === 0) {
        delete next[file.path]
      } else {
        next[file.path] = rules
      }
      return next
    })
  }

  const resetRules = (file: SelectedCsvFile) => {
    resetExportState()
    setRulesByFile((prev) => {
      const next = { ...prev }
      delete next[file.path]
      return next
    })
  }

  const isIndividualFlow = selectedFiles.length === 1
  const isBatchFlow = selectedFiles.length > 1
  const previewFileName = ensureReportExtension(outputFileName.trim() || 'reporte', format)
  const hasBatchResult = isBatchFlow && !isExporting && batchItems.length > 0
  const hasExportResult = exportResult !== null || hasBatchResult

  return (
    <div className="space-y-5">
      {/* Import + destination */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-[1.6fr_1fr]">
        <div
          onDragOver={(e) => {
            e.preventDefault()
            setIsDragging(true)
          }}
          onDragLeave={() => setIsDragging(false)}
          onDrop={handleDrop}
          className={cn(
            'relative flex flex-col items-center justify-center overflow-hidden rounded-xl border border-dashed px-8 py-10 text-center transition-colors',
            isDragging
              ? 'border-signal-500 bg-signal-50'
              : 'border-line-strong bg-surface hover:border-ink-500/60',
            isExporting && 'pointer-events-none opacity-60'
          )}
        >
          <div
            className="pointer-events-none absolute inset-x-0 top-0 h-px bg-gradient-to-r from-transparent via-signal-400/60 to-transparent"
            aria-hidden="true"
          />
          <div
            className={cn(
              'mb-4 flex size-12 items-center justify-center rounded-lg border transition-colors',
              isDragging
                ? 'border-signal-200 bg-surface text-signal-600'
                : 'border-line bg-paper text-ink-500'
            )}
          >
            <UploadCloud className="size-6" strokeWidth={1.7} />
          </div>
          <h2 className="text-[15px] font-semibold tracking-[-0.01em] text-ink-900">
            Arrastra uno o varios archivos CSV aquí
          </h2>
          <p className="mt-1 max-w-md text-xs leading-5 text-ink-500">
            Exportaciones de CRM en formato .csv con codificación UTF-8. Nada se modifica: la
            limpieza se aplica en memoria.
          </p>
          <div className="mt-4 flex flex-wrap items-center justify-center gap-2">
            <Button variant="primary" onClick={handlePickFiles} disabled={isExporting}>
              <FolderOpen />
              Seleccionar archivos CSV
            </Button>
            <span className="text-[11px] text-ink-500">o suelta los archivos sobre esta zona</span>
          </div>
          <p className="mt-3 max-w-md text-[11px] leading-4 text-ink-500">
            Puedes elegir uno o varios. Si eliges varios, se genera un reporte independiente por
            archivo.
          </p>
        </div>

        <div className="flex flex-col justify-between rounded-xl border border-line bg-surface p-4">
          <div className="flex items-start gap-3">
            <span className="flex size-8 shrink-0 items-center justify-center rounded-md bg-paper text-ink-500">
              <FolderTree className="size-4" strokeWidth={1.8} />
            </span>
            <div className="min-w-0">
              <p className="text-xs font-medium text-ink-700">Carpeta de destino predeterminada</p>
              <p
                className="mt-1 break-all font-mono text-[11px] leading-4 text-ink-600"
                title={exportPath}
              >
                {exportPath || 'No definida'}
              </p>
            </div>
          </div>
          <Button variant="ghost" size="sm" className="mt-3 self-start px-0" onClick={onOpenSettings}>
            <FolderOpen className="size-3.5" />
            Cambiar carpeta en Configuración
          </Button>
        </div>
      </div>

      {errorMessage && (
        <div className="flex items-start justify-between gap-3 rounded-lg border border-red-200 bg-red-50 p-3 text-xs text-red-800">
          <div className="flex items-start gap-2">
            <AlertTriangle className="mt-0.5 size-4 shrink-0 text-red-600" />
            <span className="leading-5">{errorMessage}</span>
          </div>
          <button
            type="button"
            onClick={() => setErrorMessage(null)}
            className="rounded p-0.5 text-red-500 transition-colors hover:text-red-700"
            aria-label="Cerrar aviso"
          >
            <X className="size-3.5" />
          </button>
        </div>
      )}

      {/* Selected files workspace */}
      {selectedFiles.length > 0 && (
        <div className="overflow-hidden rounded-xl border border-line bg-surface">
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-line px-5 py-3">
            <div className="flex flex-wrap items-center gap-2.5">
              <h3 className="text-[13px] font-semibold text-ink-900">
                Archivos listos para procesar
              </h3>
              <Badge tone="neutral">{selectedFiles.length}</Badge>
              <span className="text-[11px] text-ink-500">
                {isIndividualFlow
                  ? '1 archivo · reporte con detalle completo'
                  : `${selectedFiles.length} archivos · un reporte por CSV`}
              </span>
            </div>
            <button
              type="button"
              onClick={handleClearAll}
              disabled={isExporting}
              className="text-[11px] font-medium text-ink-500 transition-colors hover:text-red-600 disabled:cursor-not-allowed disabled:opacity-50"
            >
              Quitar todos
            </button>
          </div>

          {/* Cleaning strip */}
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-line bg-paper/60 px-5 py-2.5">
            <div className="flex min-w-0 items-center gap-2 text-[11px] text-ink-600">
              <BroomSparkles className="size-3.5 shrink-0 text-signal-600" />
              {describeWorkbenchState(
                configuredFilesCount,
                primaryFile,
                primaryRulesSummary,
                selectedFiles.length
              )}
            </div>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => setCleaningTargetFile(primaryFile)}
              disabled={!primaryFile || isExporting}
            >
              Configurar reglas de limpieza
            </Button>
          </div>

          <div className="divide-y divide-line">
            {selectedFiles.map((file) => {
              const fileRules = rulesFor(file)
              const fileRuleCount = describeCleaningRules(fileRules).length
              return (
                <div
                  key={file.id}
                  className="flex flex-wrap items-center justify-between gap-3 px-5 py-3 transition-colors hover:bg-paper/40"
                >
                  <div className="flex min-w-0 items-center gap-3">
                    <span className="flex size-9 shrink-0 items-center justify-center rounded-md border border-line bg-paper text-ink-500">
                      <FileText className="size-4" strokeWidth={1.8} />
                    </span>
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <p className="truncate text-[13px] font-medium text-ink-900">{file.name}</p>
                        {fileRuleCount > 0 && (
                          <Badge tone="signal">
                            <BroomSparkles className="size-2.5" />
                            {fileRuleCount} regla{fileRuleCount === 1 ? '' : 's'}
                          </Badge>
                        )}
                      </div>
                      <p className="truncate font-mono text-[10.5px] text-ink-500" title={file.path}>
                        {formatFileSize(file.size)} · {file.path}
                      </p>
                    </div>
                  </div>

                  <div className="flex items-center gap-1">
                    <Button
                      variant="ghost"
                      size="icon"
                      title="Reglas de limpieza"
                      aria-label={`Reglas de limpieza de ${file.name}`}
                      onClick={() => setCleaningTargetFile(file)}
                      disabled={isExporting}
                    >
                      <BroomSparkles className="size-3.5" />
                    </Button>
                    <Button
                      variant="ghost"
                      size="icon"
                      title="Ver vista previa del CSV"
                      aria-label={`Vista previa de ${file.name}`}
                      onClick={() => setPreviewTargetFile(file)}
                    >
                      <Eye className="size-3.5" />
                    </Button>
                    <Button
                      variant="ghost"
                      size="icon"
                      title="Quitar archivo"
                      aria-label={`Quitar ${file.name}`}
                      onClick={() => handleRemoveFile(file.id)}
                      disabled={isExporting}
                      className="hover:bg-red-50 hover:text-red-600"
                    >
                      <Trash2 className="size-3.5" />
                    </Button>
                  </div>
                </div>
              )
            })}
          </div>

          {/* Export form */}
          <div className="border-t border-line bg-paper/40 px-5 py-4">
            <div className="mb-4">
              <p className="text-[13px] font-semibold text-ink-900">Salida del reporte</p>
              <p className="mt-0.5 text-[10.5px] leading-4 text-ink-500">
                {isIndividualFlow
                  ? 'Nombre, formato y carpeta para este archivo.'
                  : 'Nombre base, formato y carpeta para los reportes del lote.'}
              </p>
            </div>

            <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-12 xl:items-start">
              <div className="min-w-0 md:col-span-2 xl:col-span-12">
                <div className="flex items-center justify-between gap-3">
                  <Label htmlFor="report-title">Título del reporte (opcional)</Label>
                  <span className="font-mono text-[10.5px] text-ink-500">
                    {reportTitle.length}/80
                  </span>
                </div>
                <Input
                  id="report-title"
                  type="text"
                  value={reportTitle}
                  maxLength={80}
                  disabled={isExporting}
                  aria-describedby="report-title-help"
                  onChange={(e) => {
                    resetExportState()
                    setReportTitle(e.target.value)
                  }}
                  placeholder="ej. Reporte de ventas de octubre"
                />
                <p
                  id="report-title-help"
                  className="mt-1 text-[10.5px] leading-4 text-ink-500"
                >
                  {isIndividualFlow
                    ? 'Aparece en el reporte y en sus propiedades. Si lo dejas vacío, se usa «Reporte comercial».'
                    : 'Se aplica a todos los reportes del lote. Si lo dejas vacío, se usa «Reporte comercial».'}
                </p>
              </div>

              <div className="min-w-0 md:col-span-2 xl:col-span-5">
                <Label htmlFor="output-filename">
                  {isIndividualFlow
                    ? `Nombre del archivo ${reportFormatLabel(format)} (sin ruta)`
                    : `Nombre base de los archivos ${reportFormatLabel(format)}`}
                </Label>
                <div className="mt-1 flex items-center gap-2">
                  <Input
                    id="output-filename"
                    type="text"
                    value={outputFileName}
                    disabled={isExporting}
                    title={previewFileName}
                    aria-describedby="output-filename-help"
                    onChange={(e) => {
                      resetExportState()
                      outputNameTouchedRef.current = true
                      setOutputFileName(e.target.value)
                    }}
                    placeholder="ej. reporte_clientes"
                  />
                  <span className="font-mono text-[11px] text-ink-500">.{format}</span>
                </div>
                <p
                  id="output-filename-help"
                  className="mt-1 text-[10.5px] leading-4 text-ink-500"
                >
                  {isIndividualFlow
                    ? 'Se guarda en la carpeta de esta exportación.'
                    : 'Nombre base opcional. Se agrega el nombre de cada CSV y un sufijo si se repite.'}
                </p>
              </div>

              <div className="min-w-0 md:col-span-1 xl:col-span-3">
                <span id="report-format-label" className="text-xs font-medium text-ink-700">
                  Formato
                </span>
                <div
                  role="radiogroup"
                  aria-labelledby="report-format-label"
                  aria-describedby="report-format-help"
                  className="mt-1 grid h-9 grid-cols-2 gap-1 rounded-lg border border-line bg-surface p-1"
                >
                  {(
                    [
                      {
                        id: 'xlsx' as ReportFormat,
                        label: 'Excel',
                        description: 'Libro completo con hojas, RAW y gráficas.',
                        icon: FileSpreadsheet,
                      },
                      {
                        id: 'pdf' as ReportFormat,
                        label: 'PDF',
                        description: 'Resumen ejecutivo sin filas RAW ni datos de contacto.',
                        icon: FileText,
                      },
                    ] as const
                  ).map((option) => {
                    const isActive = format === option.id
                    const Icon = option.icon
                    return (
                      <button
                        key={option.id}
                        type="button"
                        role="radio"
                        aria-checked={isActive}
                        aria-label={`${option.label}: ${option.description}`}
                        disabled={isExporting}
                        onClick={() => {
                          if (isExporting) return
                          resetExportState()
                          setFormat(option.id)
                        }}
                        className={cn(
                          'flex items-center justify-center gap-1.5 rounded-md px-2 text-[11.5px] font-semibold transition-colors',
                          isActive
                            ? 'bg-signal-600 text-white'
                            : 'text-ink-600 hover:bg-paper',
                          isExporting && 'cursor-not-allowed opacity-60'
                        )}
                      >
                        <Icon className="size-3.5" />
                        {option.label}
                      </button>
                    )
                  })}
                </div>
                <p id="report-format-help" className="mt-1 text-[10.5px] leading-4 text-ink-500">
                  {format === 'pdf'
                    ? 'PDF ejecutivo: KPIs y gráficas, sin datos personales.'
                    : isIndividualFlow
                      ? 'Libro completo con hojas, RAW y gráficas.'
                      : 'Se genera un archivo por CSV en el formato elegido.'}
                </p>
              </div>

              <div className="min-w-0 md:col-span-1 xl:col-span-4">
                {isIndividualFlow ? (
                  <Label htmlFor="export-folder">Carpeta de esta exportación</Label>
                ) : (
                  <span className="text-xs font-medium text-ink-700">Carpeta de exportación</span>
                )}
                {isIndividualFlow ? (
                  <>
                    <div className="mt-1 flex items-center gap-2">
                      <div className="flex h-9 min-w-0 flex-1 items-center gap-2 rounded-lg border border-line bg-surface px-3 focus-within:border-signal-500">
                        <FolderOpen className="size-3.5 shrink-0 text-ink-500" />
                        <input
                          id="export-folder"
                          type="text"
                          value={customExportPath}
                          disabled={isExporting}
                          aria-describedby="export-folder-help"
                          onChange={(event) => setCustomExportPath(event.target.value)}
                          title={customExportPath}
                          className="min-w-0 flex-1 bg-transparent font-mono text-[11px] text-ink-700 outline-none disabled:opacity-60"
                          placeholder="Escribe una ruta absoluta"
                        />
                      </div>
                      <Button
                        variant="secondary"
                        size="sm"
                        onClick={() => void handlePickExportFolder()}
                        disabled={isExporting}
                        aria-label="Elegir carpeta para esta exportación"
                      >
                        <FolderTree className="size-3.5" />
                        Elegir
                      </Button>
                    </div>
                    <div
                      id="export-folder-help"
                      className="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1 text-[10.5px] leading-4 text-ink-500"
                    >
                      <span>
                        Solo se aplica a esta exportación; no cambia tu carpeta predeterminada.
                      </span>
                      {customExportPath.trim() !== exportPath.trim() && (
                        <button
                          type="button"
                          onClick={handleUseDefaultFolder}
                          disabled={isExporting}
                          className="font-medium text-signal-700 underline-offset-2 hover:underline disabled:opacity-50"
                        >
                          Usar carpeta predeterminada
                        </button>
                      )}
                    </div>
                  </>
                ) : (
                  <>
                    <div className="mt-1 flex h-9 items-center gap-2 rounded-lg border border-line bg-surface px-3">
                      <FolderOpen className="size-3.5 shrink-0 text-ink-500" />
                      <span
                        className="truncate font-mono text-[11px] text-ink-600"
                        title={exportPath}
                      >
                        {exportPath || 'Sin carpeta configurada'}
                      </span>
                    </div>
                    <p className="mt-1 text-[10.5px] leading-4 text-ink-500">
                      Se aplica a los {selectedFiles.length} reportes. Cambia la carpeta en
                      Configuración.
                    </p>
                  </>
                )}
              </div>
            </div>

            <div className="mt-4 flex flex-col gap-3 border-t border-line pt-4 sm:flex-row sm:items-center sm:justify-between">
              <p className="flex min-w-0 items-center gap-2 text-[11px] leading-4 text-ink-500">
                {hasExportResult ? (
                  <FileCheck aria-hidden="true" className="size-3.5 shrink-0 text-emerald-600" />
                ) : format === 'pdf' ? (
                  <FileText aria-hidden="true" className="size-3.5 shrink-0 text-signal-600" />
                ) : (
                  <FileSpreadsheet
                    aria-hidden="true"
                    className="size-3.5 shrink-0 text-signal-600"
                  />
                )}
                <span className="truncate">
                  {exportResult ? (
                    'Reporte generado en la carpeta elegida.'
                  ) : hasBatchResult ? (
                    <>
                      Se procesaron {selectedFiles.length} archivos. Revisa el detalle abajo.
                    </>
                  ) : isIndividualFlow ? (
                    <>
                      Se generará{' '}
                      <span
                        className="font-mono text-[10.5px] font-medium text-ink-700"
                        title={previewFileName}
                      >
                        {previewFileName}
                      </span>{' '}
                      en la carpeta elegida.
                    </>
                  ) : (
                    <>
                      Se generarán {selectedFiles.length} reportes{' '}
                      {reportFormatLabel(format)}, uno por CSV, en la carpeta configurada.
                    </>
                  )}
                </span>
              </p>
              <Button
                variant="primary"
                size="lg"
                disabled={!canProcess}
                aria-busy={isExporting}
                className="w-full shrink-0 gap-2 sm:w-auto"
                onClick={handleProcess}
              >
                {isExporting ? (
                  <Loader2 className="animate-spin" />
                ) : (
                  <Play className="fill-current" />
                )}
                {isExporting ? 'Generando reporte…' : 'Procesar y Exportar'}
                {!isExporting && <ArrowRight className="opacity-70" />}
              </Button>
            </div>
          </div>

          {isBatchFlow && batchItems.length > 0 && (
            <div className="border-t border-line bg-paper/20 px-5 py-4">
              <BatchExportPanel
                items={batchItems}
                isExporting={isExporting}
                openerError={openerError}
                onOpenFile={(path) => void handleOpenFile(path)}
                onRevealInFolder={(path) => void handleRevealInFolder(path)}
                onOpenSettings={onOpenSettings}
                onOpenLibrary={onOpenLibrary}
              />
            </div>
          )}
        </div>
      )}

      {isExporting && isIndividualFlow && (
        <div
          role="status"
          aria-live="polite"
          className="flex items-start gap-3 rounded-xl border border-signal-200 bg-signal-50/70 px-5 py-4"
        >
          <Loader2 className="mt-0.5 size-4 shrink-0 animate-spin text-signal-700" />
          <div>
            <p className="text-[13px] font-semibold text-ink-900">Generando el reporte…</p>
            <p className="mt-0.5 text-[11px] leading-5 text-ink-600">
              Leyendo el CSV, aplicando la limpieza y escribiendo el{' '}
              {format === 'pdf' ? 'PDF ejecutivo' : 'libro XLSX'} en{' '}
              <span className="font-mono">{customExportPath.trim() || 'la carpeta elegida'}</span>.
            </p>
          </div>
        </div>
      )}

      {exportResult && !isExporting && (
        <div className="rounded-xl border border-emerald-200 bg-emerald-50/60 p-5">
          <div className="flex items-start gap-3">
            <span className="flex size-10 shrink-0 items-center justify-center rounded-full bg-emerald-100 text-emerald-700">
              <FileCheck className="size-5" />
            </span>
            <div className="min-w-0 flex-1">
              <h3 className="text-[13px] font-semibold text-ink-900">Reporte generado</h3>
              <p className="mt-1 truncate text-sm font-medium text-ink-800">
                {exportResult.fileName}
              </p>
              <p className="mt-0.5 break-all font-mono text-[10.5px] text-ink-500">
                {exportResult.filePath}
              </p>
              <p className="mt-2 text-[11px] text-ink-600">
                {exportResult.totalRecords} registro
                {exportResult.totalRecords === 1 ? '' : 's'} incluido
                {exportResult.totalRecords === 1 ? '' : 's'} ·{' '}
                {exportResult.conversionRecords} venta
                {exportResult.conversionRecords === 1 ? ' realizada' : 's realizadas'} ·{' '}
                {exportResult.elapsedMs} ms
              </p>

              {exportResult.warnings.length > 0 && (
                <div className="mt-3 space-y-1 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-[11px] leading-5 text-amber-900">
                  {exportResult.warnings.slice(0, 4).map((warning) => (
                    <div key={warning} className="flex items-start gap-1.5">
                      <AlertTriangle className="mt-0.5 size-3 shrink-0 text-amber-600" />
                      <span>{warning}</span>
                    </div>
                  ))}
                  {exportResult.warnings.length > 4 && (
                    <p className="pl-[18px] text-amber-700">
                      y {exportResult.warnings.length - 4} advertencia
                      {exportResult.warnings.length - 4 === 1 ? '' : 's'} más en el reporte.
                    </p>
                  )}
                </div>
              )}

              <div className="mt-3 flex flex-wrap items-center gap-2">
                <Button variant="primary" size="sm" onClick={() => void handleOpenFile()}>
                  <ExternalLink className="size-3.5" />
                  Abrir archivo
                </Button>
                <Button variant="secondary" size="sm" onClick={() => void handleRevealInFolder()}>
                  <FolderOpen className="size-3.5" />
                  Mostrar en carpeta
                </Button>
                {onOpenLibrary && (
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => onOpenLibrary('reports')}
                  >
                    <Library className="size-3.5" />
                    Ver reportes
                  </Button>
                )}
              </div>

              {openerError && (
                <p role="alert" className="mt-2 text-[11px] text-red-700">
                  {openerError}
                </p>
              )}
            </div>
          </div>
        </div>
      )}

      {exportError && (
        <div
          role="alert"
          className="flex items-start gap-3 rounded-xl border border-red-200 bg-red-50 px-5 py-4"
        >
          <AlertTriangle className="mt-0.5 size-4 shrink-0 text-red-600" />
          <div className="min-w-0">
            <p className="text-[13px] font-semibold text-red-900">No se pudo generar el reporte</p>
            <p className="mt-1 whitespace-pre-line text-[11px] leading-5 text-red-800">
              {exportError.message}
            </p>
            {exportError.code === 'folderNotWritable' && (
              <Button variant="secondary" size="sm" className="mt-2" onClick={onOpenSettings}>
                <FolderTree className="size-3.5" />
                Abrir Configuración
              </Button>
            )}
          </div>
          <button
            type="button"
            aria-label="Cerrar mensaje de error"
            className="ml-auto text-red-500 transition-colors hover:text-red-700"
            onClick={() => setExportError(null)}
          >
            <X className="size-3.5" />
          </button>
        </div>
      )}

      {cleaningTargetFile && (
        <CleaningConfigModal
          filePath={cleaningTargetFile.path}
          fileName={cleaningTargetFile.name}
          activeRules={rulesFor(cleaningTargetFile)}
          statuses={statuses}
          onApplyRules={(rules) => applyRules(cleaningTargetFile, rules)}
          onResetRules={() => resetRules(cleaningTargetFile)}
          onClose={() => setCleaningTargetFile(null)}
        />
      )}

      {previewTargetFile && (
        <CsvPreviewModal
          filePath={previewTargetFile.path}
          fileName={previewTargetFile.name}
          onClose={() => setPreviewTargetFile(null)}
        />
      )}

      {overwritePrompt && (
        <OverwriteDialog
          open
          fileName={overwritePrompt.fileName}
          suggestedName={overwritePrompt.suggestedName}
          onReplace={() => runExport(true)}
          onUseAlternative={(name) => {
            outputNameTouchedRef.current = true
            setOutputFileName(name.replace(/\.(xlsx|pdf)$/i, ''))
            void runExport(false, name)
          }}
          onCancel={() => setOverwritePrompt(null)}
        />
      )}
    </div>
  )
}

function messageFromUnknown(error: unknown): string {
  if (typeof error === 'string' && error.trim().length > 0) return error
  if (error instanceof Error && error.message) return error.message
  return 'No se pudo abrir el archivo. Verifica que siga existiendo en la carpeta de exportación.'
}

function describeWorkbenchState(
  configuredFilesCount: number,
  primaryFile: SelectedCsvFile | undefined,
  primaryRulesSummary: string[],
  fileCount: number
): React.ReactNode {
  if (fileCount === 1) {
    if (primaryRulesSummary.length === 0) {
      return 'Sin reglas aplicadas. Puedes filtrar fechas, duplicados y estatus antes de exportar.'
    }
    return (
      <span className="truncate">
        Limpieza activa en {primaryFile?.name}: {primaryRulesSummary.join(' · ')}
      </span>
    )
  }

  if (configuredFilesCount === 0) {
    return 'Cada archivo conserva sus propias reglas de limpieza. Configúralas por archivo.'
  }

  return `${configuredFilesCount} archivo(s) con reglas configuradas.`
}
