import React, { useEffect, useMemo, useState } from 'react'
import {
  CheckCircle2,
  CircleSlash,
  ListChecks,
  LoaderCircle,
  Play,
  RotateCcw,
  BroomSparkles,
} from 'lucide-react'
import type { DimensionCategory } from '../../../types/dimensions'
import {
  DEFAULT_CLEANING_RULES,
  RECOMMENDED_CLEANING_RULES,
  describeCleaningRules,
  type CleaningRules,
  type CleaningSummary,
} from '../../../types/cleaning'
import { applyCleaningRulesApi, getCsvPreviewApi } from '../../../lib/tauri'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '../../../components/ui/dialog'
import { Badge } from '../../../components/ui/badge'
import { Button } from '../../../components/ui/button'
import { cn } from '../../../lib/utils'
import { CleaningImpactPanel } from './CleaningImpactPanel'
import { CleaningRulesPanel } from './CleaningRulesPanel'

interface CleaningConfigModalProps {
  filePath: string
  fileName: string
  activeRules: CleaningRules
  statuses: DimensionCategory[]
  onApplyRules: (rules: CleaningRules) => void
  onResetRules: () => void
  onClose: () => void
}

type CleaningTab = 'rules' | 'impact'

function normalizeHeader(value: string): string {
  return value
    .trim()
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
}

function buildInitialRules(activeRules: CleaningRules): CleaningRules {
  return {
    ...DEFAULT_CLEANING_RULES,
    ...activeRules,
    excludedStatuses: [...(activeRules.excludedStatuses ?? [])],
    dateFilter: activeRules.dateFilter
      ? { ...activeRules.dateFilter, dateFormat: activeRules.dateFilter.dateFormat ?? 'auto' }
      : undefined,
    deduplication: activeRules.deduplication
      ? {
          ...activeRules.deduplication,
          columns: [...activeRules.deduplication.columns],
        }
      : undefined,
  }
}

export const CleaningConfigModal: React.FC<CleaningConfigModalProps> = ({
  filePath,
  fileName,
  activeRules,
  statuses,
  onApplyRules,
  onResetRules,
  onClose,
}) => {
  const [rules, setRules] = useState<CleaningRules>(() => buildInitialRules(activeRules))
  const [headers, setHeaders] = useState<string[]>([])
  const [delimiter, setDelimiter] = useState<string | undefined>(undefined)
  const [loadingHeaders, setLoadingHeaders] = useState(true)
  const [headerError, setHeaderError] = useState<string | null>(null)
  const [summary, setSummary] = useState<CleaningSummary | null>(null)
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [dirty, setDirty] = useState(false)
  const [activeTab, setActiveTab] = useState<CleaningTab>('rules')

  useEffect(() => {
    let cancelled = false

    async function fetchHeaders() {
      setLoadingHeaders(true)
      setHeaderError(null)
      try {
        const preview = await getCsvPreviewApi(filePath, undefined, 5)
        if (cancelled) return
        setHeaders(preview.headers)
        setDelimiter(preview.delimiter)
      } catch (err) {
        if (!cancelled) {
          setHeaderError(
            err instanceof Error
              ? err.message
              : 'No se pudieron leer las columnas del archivo CSV.'
          )
        }
      } finally {
        if (!cancelled) setLoadingHeaders(false)
      }
    }

    fetchHeaders()
    return () => {
      cancelled = true
    }
  }, [filePath])

  const statusColumnName = useMemo(() => {
    const aliases = ['estatus', 'status', 'estado', 'etapa', 'situacion']
    return headers.find((header) => aliases.includes(normalizeHeader(header))) ?? null
  }, [headers])

  const activeRuleCount = describeCleaningRules(rules).length
  const canApply = activeRuleCount === 0 || (summary !== null && !dirty)

  const updateRules = (updater: (previous: CleaningRules) => CleaningRules) => {
    setRules((previous) => updater(previous))
    setDirty(true)
    setError(null)
  }

  const handleUseRecommended = () => {
    setRules({
      ...RECOMMENDED_CLEANING_RULES,
      excludedStatuses: [...RECOMMENDED_CLEANING_RULES.excludedStatuses],
    })
    setSummary(null)
    setDirty(true)
    setError(null)
  }

  const handleResetForm = () => {
    setRules({ ...DEFAULT_CLEANING_RULES, excludedStatuses: [] })
    setSummary(null)
    setDirty(true)
    setError(null)
  }

  const handleRestoreOriginal = () => {
    onResetRules()
    onClose()
  }

  const handleSimulate = async () => {
    if (rules.dateFilter?.startDate && rules.dateFilter?.endDate) {
      if (rules.dateFilter.startDate > rules.dateFilter.endDate) {
        setError('La fecha inicial no puede ser posterior a la fecha final.')
        setActiveTab('impact')
        return
      }
    }

    setLoading(true)
    setError(null)
    setActiveTab('impact')
    try {
      const result = await applyCleaningRulesApi(filePath, rules, delimiter)
      setSummary(result)
      setDirty(false)
    } catch (err) {
      setError(
        typeof err === 'string'
          ? err
          : err instanceof Error
            ? err.message
            : 'Error al simular las reglas de limpieza.'
      )
    } finally {
      setLoading(false)
    }
  }

  const handleApply = () => {
    if (!canApply) return
    onApplyRules(rules)
    onClose()
  }

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent
        size="full"
        className="h-[calc(100dvh-1rem)] max-h-[calc(100dvh-1rem)] sm:h-[calc(100dvh-3rem)] sm:max-h-[calc(100dvh-3rem)]"
      >
        <DialogHeader>
          <div className="flex flex-wrap items-center gap-2">
            <span className="flex size-8 shrink-0 items-center justify-center rounded-md bg-signal-50 text-signal-700">
              <BroomSparkles className="size-4" />
            </span>
            <div className="min-w-0">
              <DialogTitle>Reglas de limpieza</DialogTitle>
              <DialogDescription className="truncate font-mono">{fileName}</DialogDescription>
            </div>
            <Badge tone={activeRuleCount > 0 ? 'signal' : 'neutral'} className="sm:ml-1">
              {activeRuleCount === 0
                ? 'Sin reglas'
                : `${activeRuleCount} regla${activeRuleCount === 1 ? '' : 's'}`}
            </Badge>
          </div>
        </DialogHeader>

        <div className="flex gap-1 border-b border-line bg-paper/60 p-2 lg:hidden" role="tablist">
          <button
            type="button"
            id="cleaning-tab-rules"
            role="tab"
            aria-selected={activeTab === 'rules'}
            aria-controls="cleaning-panel-rules"
            onClick={() => setActiveTab('rules')}
            className={cn(
              'flex flex-1 items-center justify-center gap-1.5 rounded-md px-3 py-2 text-[12px] font-medium transition-colors',
              activeTab === 'rules'
                ? 'bg-surface text-ink-900 shadow-sm'
                : 'text-ink-500 hover:text-ink-800'
            )}
          >
            <ListChecks className="size-3.5" />
            Reglas
          </button>
          <button
            type="button"
            id="cleaning-tab-impact"
            role="tab"
            aria-selected={activeTab === 'impact'}
            aria-controls="cleaning-panel-impact"
            onClick={() => setActiveTab('impact')}
            className={cn(
              'flex flex-1 items-center justify-center gap-1.5 rounded-md px-3 py-2 text-[12px] font-medium transition-colors',
              activeTab === 'impact'
                ? 'bg-surface text-ink-900 shadow-sm'
                : 'text-ink-500 hover:text-ink-800'
            )}
          >
            <CheckCircle2 className="size-3.5" />
            Impacto
            {summary && (
              <span className="tnum rounded-full bg-signal-50 px-1.5 py-0.5 text-[10px] font-semibold text-signal-700">
                {summary.keptRows}
              </span>
            )}
          </button>
        </div>

        <div className="grid min-h-0 flex-1 grid-cols-1 overflow-hidden lg:grid-cols-[minmax(0,1.05fr)_minmax(0,0.95fr)]">
          <div
            id="cleaning-panel-rules"
            role="tabpanel"
            aria-labelledby="cleaning-tab-rules"
            className={cn(
              'min-h-0 overflow-y-auto border-line p-4 sm:p-5 lg:border-r',
              activeTab !== 'rules' && 'hidden lg:block'
            )}
          >
            <CleaningRulesPanel
              rules={rules}
              onChange={updateRules}
              headers={headers}
              statuses={statuses}
              loadingHeaders={loadingHeaders}
              headerError={headerError}
              statusColumnName={statusColumnName}
              onUseRecommended={handleUseRecommended}
            />
          </div>

          <div
            id="cleaning-panel-impact"
            role="tabpanel"
            aria-labelledby="cleaning-tab-impact"
            className={cn(
              'flex min-h-0 flex-col bg-paper/50',
              activeTab !== 'impact' && 'hidden lg:flex'
            )}
          >
            <CleaningImpactPanel
              summary={summary}
              loading={loading}
              error={error}
              stale={dirty && summary !== null}
              activeRuleCount={activeRuleCount}
            />
          </div>
        </div>

        <DialogFooter className="flex-col gap-2 px-3 py-3 sm:flex-row sm:items-center sm:justify-between sm:px-5 sm:py-3.5">
          <div className="flex items-center gap-1">
            <Button
              variant="ghost"
              size="sm"
              className="px-2 text-[12px]"
              onClick={handleResetForm}
            >
              <RotateCcw />
              Limpiar reglas
            </Button>
            <Button
              variant="ghost"
              size="sm"
              className="px-2 text-[12px]"
              onClick={handleRestoreOriginal}
            >
              <CircleSlash />
              Restaurar originales
            </Button>
          </div>

          <div className="grid grid-cols-[auto_auto_minmax(0,1fr)] items-center gap-1.5 sm:flex sm:flex-wrap sm:justify-end sm:gap-2">
            <Button
              variant="secondary"
              size="sm"
              className="sm:h-9 sm:px-3.5"
              onClick={onClose}
            >
              Cancelar
            </Button>
            <Button
              variant="secondary"
              size="sm"
              className="sm:h-9 sm:px-3.5"
              onClick={handleSimulate}
              disabled={loading}
            >
              {loading ? <LoaderCircle className="animate-spin" /> : <Play />}
              {loading ? 'Calculando…' : dirty && summary ? 'Volver a simular' : 'Simular'}
            </Button>
            <Button
              variant="primary"
              size="sm"
              className="sm:h-9 sm:px-3.5"
              onClick={handleApply}
              disabled={!canApply || loading}
            >
              <CheckCircle2 />
              Aplicar reglas
            </Button>
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
