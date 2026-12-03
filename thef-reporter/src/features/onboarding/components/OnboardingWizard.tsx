import React, { useEffect, useState } from 'react'
import type { DimensionCategory } from '../../../types/dimensions'
import {
  DEFAULT_STATUS_CATEGORIES,
  DEFAULT_PRIORITY_CATEGORIES,
  DEFAULT_SOURCE_CATEGORIES,
  DEFAULT_MEDIUM_CATEGORIES,
} from '../../../constants/defaultDimensions'
import { StepExportFolder } from './StepExportFolder'
import { StepDimensionEditor } from './StepDimensionEditor'
import { StepSummary } from './StepSummary'
import { OnboardingWelcome } from './OnboardingWelcome'
import {
  ChevronLeft,
  ChevronRight,
  Check,
  FileSpreadsheet,
  ArrowLeft,
  AlertTriangle,
  Loader2,
} from 'lucide-react'
import { Button } from '../../../components/ui/button'
import { ThemeToggle } from '../../../components/layout/ThemeToggle'
import { pickFolderDialog, validateExportFolderApi } from '../../../lib/tauri'
import type { Theme } from '../../../lib/theme'
import { cn } from '../../../lib/utils'

type WizardStage = 'welcome' | 'custom'

interface OnboardingConfig {
  exportPath: string
  statuses: DimensionCategory[]
  priorities: DimensionCategory[]
  sources: DimensionCategory[]
  mediums: DimensionCategory[]
}

interface OnboardingWizardProps {
  initialExportPath?: string
  suggestedExportPath?: string
  onComplete: (config: OnboardingConfig) => Promise<void> | void
  theme: Theme
  onToggleTheme: () => void
}

function messageFromUnknown(error: unknown, fallback: string): string {
  if (typeof error === 'string' && error.trim().length > 0) return error
  if (error instanceof Error && error.message) return error.message
  return fallback
}

function factoryConfig(exportPath: string): OnboardingConfig {
  return {
    exportPath,
    statuses: DEFAULT_STATUS_CATEGORIES,
    priorities: DEFAULT_PRIORITY_CATEGORIES,
    sources: DEFAULT_SOURCE_CATEGORIES,
    mediums: DEFAULT_MEDIUM_CATEGORIES,
  }
}

export const OnboardingWizard: React.FC<OnboardingWizardProps> = ({
  initialExportPath = '',
  suggestedExportPath = '',
  onComplete,
  theme,
  onToggleTheme,
}) => {
  const [stage, setStage] = useState<WizardStage>('welcome')
  const [currentStep, setCurrentStep] = useState(1)
  const [exportPath, setExportPath] = useState(initialExportPath || suggestedExportPath)

  useEffect(() => {
    const fallback = initialExportPath || suggestedExportPath
    if (!exportPath && fallback) {
      setExportPath(fallback)
    }
  }, [exportPath, initialExportPath, suggestedExportPath])
  const [statuses, setStatuses] = useState<DimensionCategory[]>(DEFAULT_STATUS_CATEGORIES)
  const [priorities, setPriorities] = useState<DimensionCategory[]>(DEFAULT_PRIORITY_CATEGORIES)
  const [sources, setSources] = useState<DimensionCategory[]>(DEFAULT_SOURCE_CATEGORIES)
  const [mediums, setMediums] = useState<DimensionCategory[]>(DEFAULT_MEDIUM_CATEGORIES)

  const [quickSaving, setQuickSaving] = useState(false)
  const [quickError, setQuickError] = useState<string | null>(null)
  const [stepError, setStepError] = useState<string | null>(null)
  const [submitting, setSubmitting] = useState(false)

  const stepsList = [
    { number: 1, label: 'Carpeta de salida', hint: 'Dónde se guardan los reportes' },
    { number: 2, label: 'Estatus comerciales', hint: 'Venta y seguimiento' },
    { number: 3, label: 'Niveles de prioridad', hint: 'Urgencia del lead' },
    { number: 4, label: 'Plataformas de origen', hint: 'Canal de llegada' },
    { number: 5, label: 'Medios de captación', hint: 'Tipo de campaña' },
    { number: 6, label: 'Confirmación', hint: 'Resumen y entrada' },
  ]

  const runQuickSetup = async (folder: string) => {
    if (quickSaving) return

    if (!folder.trim()) {
      setQuickError(
        'No se pudo determinar una carpeta en este sistema. Elige una carpeta o usa la configuración personalizada.'
      )
      return
    }

    setQuickSaving(true)
    setQuickError(null)
    try {
      await validateExportFolderApi(folder)
      await onComplete(factoryConfig(folder))
    } catch (error) {
      setQuickError(
        messageFromUnknown(
          error,
          'No se pudo preparar la carpeta de exportación. Elige otra carpeta o usa la configuración personalizada.'
        )
      )
    } finally {
      setQuickSaving(false)
    }
  }

  const handlePickQuickFolder = async () => {
    if (quickSaving) return
    try {
      const chosen = await pickFolderDialog(suggestedExportPath || exportPath || undefined)
      if (chosen) await runQuickSetup(chosen)
    } catch (error) {
      setQuickError(
        messageFromUnknown(error, 'No se pudo abrir el selector de carpetas. Inténtalo de nuevo.')
      )
    }
  }

  const handleNext = async () => {
    if (submitting) return

    if (currentStep === 1) {
      if (!exportPath.trim()) {
        setStepError('Elige una carpeta de exportación antes de continuar.')
        return
      }

      setSubmitting(true)
      setStepError(null)
      try {
        await validateExportFolderApi(exportPath)
        setCurrentStep(2)
      } catch (error) {
        setStepError(
          messageFromUnknown(
            error,
            'La carpeta elegida no existe o no permite escribir archivos. Elige otra.'
          )
        )
      } finally {
        setSubmitting(false)
      }
      return
    }

    if (currentStep < 6) {
      setStepError(null)
      setCurrentStep((prev) => prev + 1)
      return
    }

    setSubmitting(true)
    setStepError(null)
    try {
      await validateExportFolderApi(exportPath)
      await onComplete({ exportPath, statuses, priorities, sources, mediums })
    } catch (error) {
      setStepError(
        messageFromUnknown(
          error,
          'No se pudo guardar la configuración. Revisa la carpeta de salida e inténtalo de nuevo.'
        )
      )
    } finally {
      setSubmitting(false)
    }
  }

  const handleBack = () => {
    if (currentStep > 1) setCurrentStep((prev) => prev - 1)
  }

  if (stage === 'welcome') {
    return (
      <OnboardingWelcome
        suggestedExportPath={suggestedExportPath || initialExportPath}
        isSaving={quickSaving}
        error={quickError}
        theme={theme}
        onToggleTheme={onToggleTheme}
        onQuickSetup={() => void runQuickSetup(suggestedExportPath || initialExportPath)}
        onPickQuickFolder={() => void handlePickQuickFolder()}
        onCustomSetup={() => {
          setQuickError(null)
          setStepError(null)
          setCurrentStep(1)
          setStage('custom')
        }}
      />
    )
  }

  return (
    <div className="flex min-h-screen w-full flex-col bg-paper font-sans text-ink-900">
      <header className="flex h-16 shrink-0 items-center justify-between gap-3 border-b border-line bg-surface px-4 sm:px-6">
        <div className="flex min-w-0 items-center gap-2.5">
          <span className="flex size-8 shrink-0 items-center justify-center rounded-md bg-signal-600 text-white">
            <FileSpreadsheet className="size-[18px]" strokeWidth={1.9} />
          </span>
          <div className="min-w-0">
            <p className="text-[13px] font-semibold leading-tight tracking-[-0.01em]">
              Reportes CRM
            </p>
            <p className="text-[11px] leading-tight text-ink-500">Configuración personalizada</p>
          </div>
        </div>

        <div className="flex items-center gap-3">
          <button
            type="button"
            onClick={() => {
              setStepError(null)
              setStage('welcome')
            }}
            className="hidden items-center gap-1.5 text-[11px] font-medium text-ink-500 transition-colors hover:text-ink-800 sm:flex"
          >
            <ArrowLeft className="size-3.5" />
            Cambiar tipo de configuración
          </button>
          <ThemeToggle theme={theme} onToggle={onToggleTheme} />
          <span className="rounded-md border border-line bg-paper px-2 py-1 text-[11px] font-medium text-ink-600">
            Paso {currentStep} de 6
          </span>
        </div>
      </header>

      <div className="mx-auto grid w-full max-w-6xl flex-1 grid-cols-1 gap-5 px-4 py-5 sm:gap-8 sm:px-6 sm:py-8 lg:grid-cols-[250px_1fr]">
        {/* Steps rail */}
        <nav aria-label="Pasos de configuración" className="lg:pt-2">
          <ol className="flex gap-1 overflow-x-auto pb-1 lg:flex-col lg:gap-0.5 lg:overflow-visible lg:pb-0">
            {stepsList.map((step) => {
              const isCompleted = step.number < currentStep
              const isCurrent = step.number === currentStep
              return (
                <li key={step.number} className="shrink-0">
                  <button
                    type="button"
                    onClick={() => setCurrentStep(step.number)}
                    className={cn(
                      'flex w-full items-start gap-3 rounded-lg px-2.5 py-2.5 text-left transition-colors',
                      isCurrent ? 'bg-surface' : 'hover:bg-surface/60'
                    )}
                    aria-current={isCurrent ? 'step' : undefined}
                  >
                    <span
                      className={cn(
                        'tnum mt-0.5 flex size-6 shrink-0 items-center justify-center rounded-full border text-[11px] font-semibold',
                        isCompleted
                          ? 'border-signal-600 bg-signal-600 text-white'
                          : isCurrent
                            ? 'border-signal-600 bg-signal-50 text-signal-700'
                            : 'border-line-strong bg-transparent text-ink-500'
                      )}
                    >
                      {isCompleted ? <Check className="size-3.5" strokeWidth={2.5} /> : step.number}
                    </span>
                    <span className="hidden min-w-0 lg:block">
                      <span
                        className={cn(
                          'block text-[12.5px] font-medium leading-tight',
                          isCurrent ? 'text-ink-900' : 'text-ink-600'
                        )}
                      >
                        {step.label}
                      </span>
                      <span className="mt-0.5 block text-[10.5px] leading-tight text-ink-500">
                        {step.hint}
                      </span>
                    </span>
                  </button>
                </li>
              )
            })}
          </ol>
        </nav>

        {/* Step content */}
        <main className="min-w-0">
          <div className="min-h-full rounded-xl border border-line bg-surface p-4 sm:p-6 lg:p-8">
            {currentStep === 1 && (
              <StepExportFolder
                exportPath={exportPath}
                suggestedExportPath={suggestedExportPath}
                onSelectPath={(path) => {
                  setStepError(null)
                  setExportPath(path)
                }}
              />
            )}

            {currentStep === 2 && (
              <StepDimensionEditor
                title="Estatus Comerciales"
                description="Define los estados de tus prospectos, sus colores y marca cuáles representan una venta realizada para calcular la tasa de venta."
                dimension="status"
                categories={statuses}
                onChangeCategories={setStatuses}
                onResetDefaults={() => setStatuses(DEFAULT_STATUS_CATEGORIES)}
                supportsConversion={true}
              />
            )}

            {currentStep === 3 && (
              <StepDimensionEditor
                title="Niveles de Prioridad"
                description="Establece los niveles de prioridad de tus prospectos para el análisis de urgencia comercial."
                dimension="priority"
                categories={priorities}
                onChangeCategories={setPriorities}
                onResetDefaults={() => setPriorities(DEFAULT_PRIORITY_CATEGORIES)}
              />
            )}

            {currentStep === 4 && (
              <StepDimensionEditor
                title="Plataformas de Origen"
                description="Configura los canales de procedencia del lead (WhatsApp, Facebook, Instagram, Web, etc.)."
                dimension="source"
                categories={sources}
                onChangeCategories={setSources}
                onResetDefaults={() => setSources(DEFAULT_SOURCE_CATEGORIES)}
              />
            )}

            {currentStep === 5 && (
              <StepDimensionEditor
                title="Medios de Captación"
                description="Gestiona los medios comerciales (Orgánico, Campaña publicitaria, Referido, Prospección)."
                dimension="medium"
                categories={mediums}
                onChangeCategories={setMediums}
                onResetDefaults={() => setMediums(DEFAULT_MEDIUM_CATEGORIES)}
              />
            )}

            {currentStep === 6 && (
              <StepSummary
                exportPath={exportPath}
                statusCategories={statuses}
                priorityCategories={priorities}
                sourceCategories={sources}
                mediumCategories={mediums}
              />
            )}
          </div>

          {stepError && (
            <div
              role="alert"
              className="mt-3 flex items-start gap-2 rounded-lg border border-red-200 bg-red-50 p-3 text-[11.5px] leading-5 text-red-800"
            >
              <AlertTriangle className="mt-0.5 size-3.5 shrink-0" />
              <span>{stepError}</span>
            </div>
          )}
        </main>
      </div>

      <footer className="border-t border-line bg-surface px-6 py-3.5">
        <div className="mx-auto flex max-w-6xl items-center justify-between gap-3">
          <Button variant="secondary" onClick={handleBack} disabled={currentStep === 1 || submitting}>
            <ChevronLeft />
            Anterior
          </Button>

          <Button variant="primary" onClick={() => void handleNext()} disabled={submitting}>
            {currentStep === 6 ? (
              submitting ? (
                <>
                  <Loader2 className="animate-spin" />
                  Guardando configuración…
                </>
              ) : (
                <>
                  <Check />
                  Finalizar y entrar a Inicio
                </>
              )
            ) : (
              <>
                Siguiente
                <ChevronRight />
              </>
            )}
          </Button>
        </div>
      </footer>
    </div>
  )
}
