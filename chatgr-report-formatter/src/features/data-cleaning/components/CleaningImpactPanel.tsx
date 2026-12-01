import React, { useState } from 'react'
import {
  AlertTriangle,
  CheckCircle2,
  CircleSlash,
  LoaderCircle,
  TableProperties,
} from 'lucide-react'
import type { CleaningSummary } from '../../../types/cleaning'
import { Badge } from '../../../components/ui/badge'
import { Button } from '../../../components/ui/button'
import { cn } from '../../../lib/utils'
import { CleaningPreviewTable } from './CleaningPreviewTable'
import { CleaningReconciliationBar } from './CleaningReconciliationBar'

interface CleaningImpactPanelProps {
  summary: CleaningSummary | null
  loading: boolean
  error: string | null
  stale: boolean
  activeRuleCount: number
}

export const CleaningImpactPanel: React.FC<CleaningImpactPanelProps> = ({
  summary,
  loading,
  error,
  stale,
  activeRuleCount,
}) => {
  const [showAllExcluded, setShowAllExcluded] = useState(false)

  const excludedSamples = summary?.excludedSamples ?? []
  const visibleExcluded = showAllExcluded ? excludedSamples : excludedSamples.slice(0, 6)

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <header className="flex flex-wrap items-start justify-between gap-2 border-b border-line px-4 py-3 sm:px-5">
        <div className="min-w-0">
          <h3 className="text-[13px] font-semibold text-ink-900">Impacto de la limpieza</h3>
          <p className="mt-0.5 text-[11px] leading-4 text-ink-500">
            Simula antes de aplicar los cambios. Nada se escribe en el CSV.
          </p>
        </div>
        {summary && !stale && (
          <Badge tone="signal">
            <CheckCircle2 className="size-3" />
            Simulación lista
          </Badge>
        )}
        {summary && stale && <Badge tone="warning">Resultados desactualizados</Badge>}
      </header>

      <div
        className="min-h-0 flex-1 space-y-4 overflow-y-auto px-4 py-4 sm:px-5"
        aria-live="polite"
        aria-busy={loading}
      >
        {error && (
          <div
            role="alert"
            className="flex items-start gap-2 rounded-lg border border-red-200 bg-red-50 p-2.5 text-[11px] leading-4 text-red-800"
          >
            <AlertTriangle className="mt-0.5 size-3.5 shrink-0" />
            <span>{error}</span>
          </div>
        )}

        {loading && (
          <div className="flex items-center gap-2 rounded-lg border border-line bg-surface px-3 py-3 text-[11px] font-medium text-ink-600">
            <LoaderCircle className="size-4 animate-spin text-signal-600" />
            Calculando el impacto de las reglas…
          </div>
        )}

        {!loading && !error && !summary && (
          <div className="rounded-xl border border-dashed border-line-strong bg-surface p-6 text-center">
            <TableProperties className="mx-auto mb-2 size-6 text-ink-500" />
            <p className="text-xs font-semibold text-ink-700">Aún no hay resultados</p>
            <p className="mx-auto mt-1 max-w-xs text-[11px] leading-4 text-ink-500">
              Configura tus reglas y pulsa <strong className="font-semibold">Simular</strong> para
              ver cuántas filas se conservan y por qué se excluyen las demás.
            </p>
            {activeRuleCount === 0 && (
              <p className="mx-auto mt-2 max-w-xs text-[10.5px] leading-4 text-ink-500">
                Sin reglas activas, el archivo se conservará completo.
              </p>
            )}
          </div>
        )}

        {summary && (
          <>
            {stale && (
              <div className="flex items-start gap-2 rounded-lg border border-amber-200 bg-amber-50 p-2.5 text-[11px] leading-4 text-amber-900">
                <AlertTriangle className="mt-0.5 size-3.5 shrink-0" />
                Cambiaste las reglas después de simular. Vuelve a simular para actualizar el
                impacto antes de aplicar.
              </div>
            )}

            <CleaningReconciliationBar
              total={summary.totalRows}
              kept={summary.keptRows}
              excluded={summary.excludedTotal}
            />

            <div className="grid grid-cols-3 gap-2">
              <Stat label="Originales" value={summary.totalRows} />
              <Stat label="Conservadas" value={summary.keptRows} tone="signal" />
              <Stat label="Excluidas" value={summary.excludedTotal} tone="danger" />
            </div>

            <section className="space-y-2">
              <h4 className="text-[11px] font-semibold text-ink-700">Motivos de exclusión</h4>
              <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                <ReasonRow
                  label="Fechas fuera de rango o inválidas"
                  value={summary.excludedByDate + summary.excludedByInvalidDate}
                />
                <ReasonRow label="Duplicados" value={summary.excludedByDuplicates} />
                <ReasonRow
                  label="Vacías o incompletas"
                  value={summary.excludedByEmpty + summary.excludedByInvalid}
                />
                <ReasonRow label="Estatus excluido" value={summary.excludedByStatus} />
              </div>
              {summary.excludedTotal === 0 && (
                <p className="flex items-center gap-1.5 text-[11px] text-ink-500">
                  <CheckCircle2 className="size-3.5 text-signal-600" />
                  Ninguna fila fue excluida con las reglas actuales.
                </p>
              )}
            </section>

            {summary.warnings.length > 0 && (
              <section className="space-y-1.5">
                <h4 className="text-[11px] font-semibold text-ink-700">Avisos</h4>
                {summary.warnings.map((warning, index) => (
                  <p
                    key={`${warning}-${index}`}
                    className="flex items-start gap-1.5 rounded-md border border-amber-200 bg-amber-50 p-2 text-[11px] leading-4 text-amber-800"
                  >
                    <AlertTriangle className="mt-0.5 size-3.5 shrink-0" />
                    {warning}
                  </p>
                ))}
              </section>
            )}

            <section className="space-y-2">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h4 className="text-[11px] font-semibold text-ink-700">Filas excluidas</h4>
                <span className="text-[10px] text-ink-500">
                  Muestra de hasta {summary.excludedSamples.length} registro(s)
                </span>
              </div>

              {excludedSamples.length === 0 ? (
                <p className="flex items-center gap-1.5 text-[11px] text-ink-500">
                  <CircleSlash className="size-3.5" />
                  Ninguna fila fue excluida.
                </p>
              ) : (
                <>
                  <ul className="divide-y divide-line overflow-hidden rounded-lg border border-line bg-surface">
                    {visibleExcluded.map((row) => (
                      <li key={row.rowNumber} className="flex items-start gap-2 px-2.5 py-2">
                        <span className="font-mono text-[10px] text-ink-500">
                          #{row.rowNumber}
                        </span>
                        <div className="min-w-0">
                          <p className="text-[11px] font-medium text-ink-700">{row.reason}</p>
                          <p className="truncate font-mono text-[10px] text-ink-500">
                            {row.values.filter(Boolean).slice(0, 3).join(' · ') || '—'}
                          </p>
                        </div>
                      </li>
                    ))}
                  </ul>
                  {excludedSamples.length > 6 && (
                    <Button
                      variant="ghost"
                      size="sm"
                      className="px-0"
                      onClick={() => setShowAllExcluded((current) => !current)}
                    >
                      {showAllExcluded
                        ? 'Mostrar menos'
                        : `Ver las ${excludedSamples.length} filas de la muestra`}
                    </Button>
                  )}
                </>
              )}
            </section>

            <section className="space-y-2">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h4 className="text-[11px] font-semibold text-ink-700">
                  Vista previa de filas conservadas
                </h4>
                <span className="text-[10px] text-ink-500">
                  {summary.keptRows} fila(s) conservada(s)
                </span>
              </div>
              <CleaningPreviewTable
                headers={summary.headers}
                rows={summary.sampleCleanedRows.slice(0, 8)}
              />
              {summary.sampleCleanedRows.length > 8 && (
                <p className="text-[10px] text-ink-500">
                  Mostrando 8 de {summary.sampleCleanedRows.length} filas de la muestra.
                </p>
              )}
            </section>
          </>
        )}
      </div>
    </div>
  )
}

const Stat: React.FC<{ label: string; value: number; tone?: 'signal' | 'danger' }> = ({
  label,
  value,
  tone,
}) => (
  <div
    className={cn(
      'rounded-lg border px-2.5 py-2',
      tone === 'signal'
        ? 'border-signal-200 bg-signal-50'
        : tone === 'danger'
          ? 'border-red-200 bg-red-50'
          : 'border-line bg-surface'
    )}
  >
    <span className="block text-[10px] font-medium text-ink-500">{label}</span>
    <span
      className={cn(
        'tnum block text-lg font-semibold leading-6',
        tone === 'signal'
          ? 'text-signal-700'
          : tone === 'danger'
            ? 'text-red-700'
            : 'text-ink-900'
      )}
    >
      {value}
    </span>
  </div>
)

const ReasonRow: React.FC<{ label: string; value: number }> = ({ label, value }) => (
  <div className="flex items-center justify-between gap-2 rounded-md border border-line bg-surface px-2.5 py-1.5">
    <span className="text-[10.5px] text-ink-600">{label}</span>
    <span className="tnum text-[11px] font-semibold text-ink-800">{value}</span>
  </div>
)
