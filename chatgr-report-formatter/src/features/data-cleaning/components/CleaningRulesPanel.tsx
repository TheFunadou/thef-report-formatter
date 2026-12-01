import React, { useMemo } from 'react'
import {
  AlertTriangle,
  BroomSparkles,
  CalendarDays,
  CheckCircle2,
  CopyX,
  Filter,
  Sparkles,
} from 'lucide-react'
import type { DimensionCategory } from '../../../types/dimensions'
import {
  describeCleaningRules,
  type CleaningRules,
  type DateFormat,
} from '../../../types/cleaning'
import { Button } from '../../../components/ui/button'
import { Checkbox } from '../../../components/ui/checkbox'
import { Input, Label, Select } from '../../../components/ui/input'
import { cn } from '../../../lib/utils'
import { CleaningRuleSection } from './CleaningRuleSection'

interface CleaningRulesPanelProps {
  rules: CleaningRules
  onChange: (updater: (previous: CleaningRules) => CleaningRules) => void
  headers: string[]
  statuses: DimensionCategory[]
  loadingHeaders: boolean
  headerError: string | null
  statusColumnName: string | null
  onUseRecommended: () => void
}

const DATE_FORMAT_LABELS: Record<DateFormat, string> = {
  auto: 'Detección automática (día/mes/año)',
  iso: 'Año-Mes-Día (2026-11-23)',
  dmy: 'Día/Mes/Año (23/11/2026)',
  mdy: 'Mes/Día/Año (11/23/2026)',
}

export const CleaningRulesPanel: React.FC<CleaningRulesPanelProps> = ({
  rules,
  onChange,
  headers,
  statuses,
  loadingHeaders,
  headerError,
  statusColumnName,
  onUseRecommended,
}) => {
  const activeRuleCount = describeCleaningRules(rules).length
  const selectedDedupColumns = rules.deduplication?.columns ?? []
  const excludedStatuses = rules.excludedStatuses ?? []

  const statusOptions = useMemo(() => {
    const configured = statuses
      .filter((status) => status.matchValue.trim().length > 0)
      .map((status) => ({
        key: status.id,
        matchValue: status.matchValue,
        displayName: status.displayName,
        colorHex: status.colorHex,
      }))

    return [
      ...configured,
      {
        key: 'status-empty',
        matchValue: '',
        displayName: 'Sin estatus (vacío)',
        colorHex: '#9CA3AF',
      },
    ]
  }, [statuses])

  const toggleDedupColumn = (column: string) => {
    const columns = selectedDedupColumns.includes(column)
      ? selectedDedupColumns.filter((item) => item !== column)
      : [...selectedDedupColumns, column]

    onChange((previous) => ({
      ...previous,
      deduplication:
        columns.length > 0
          ? {
              columns,
              keep: previous.deduplication?.keep ?? 'first',
              ignoreEmptyKeys: previous.deduplication?.ignoreEmptyKeys ?? true,
            }
          : undefined,
    }))
  }

  const toggleExcludedStatus = (matchValue: string) => {
    const nextStatuses = excludedStatuses.includes(matchValue)
      ? excludedStatuses.filter((item) => item !== matchValue)
      : [...excludedStatuses, matchValue]

    onChange((previous) => ({ ...previous, excludedStatuses: nextStatuses }))
  }

  return (
    <div className="space-y-3">
      {headerError && (
        <div className="flex items-start gap-2 rounded-lg border border-amber-200 bg-amber-50 p-2.5 text-[11px] leading-4 text-amber-900">
          <AlertTriangle className="mt-0.5 size-3.5 shrink-0" />
          {headerError}
        </div>
      )}

      {activeRuleCount === 0 && (
        <div className="rounded-xl border border-dashed border-line-strong bg-surface p-4">
          <div className="flex items-start gap-2.5">
            <span className="flex size-8 shrink-0 items-center justify-center rounded-md bg-signal-50 text-signal-700">
              <BroomSparkles className="size-4" />
            </span>
            <div className="min-w-0">
              <p className="text-xs font-semibold text-ink-800">Limpieza opcional</p>
              <p className="mt-0.5 text-[11px] leading-4 text-ink-500">
                Tu CSV se conservará completo hasta que actives una regla. Puedes empezar con una
                configuración segura y ajustarla antes de simular.
              </p>
            </div>
          </div>
          <Button variant="secondary" size="sm" className="mt-3" onClick={onUseRecommended}>
            <Sparkles />
            Usar configuración recomendada
          </Button>
        </div>
      )}

      <CleaningRuleSection
        icon={CalendarDays}
        title="Rango de fechas"
        description="Filtra por una columna de fecha y un periodo concreto."
        active={Boolean(rules.dateFilter?.column)}
      >
        <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
          <div className="sm:col-span-2">
            <Label htmlFor="cleaning-date-column">Columna de fecha</Label>
            <Select
              id="cleaning-date-column"
              value={rules.dateFilter?.column ?? ''}
              onChange={(event) => {
                const column = event.target.value
                onChange((previous) => ({
                  ...previous,
                  dateFilter: column
                    ? {
                        column,
                        startDate: previous.dateFilter?.startDate,
                        endDate: previous.dateFilter?.endDate,
                        dateFormat: previous.dateFilter?.dateFormat ?? 'auto',
                      }
                    : undefined,
                }))
              }}
              className="mt-1"
              disabled={loadingHeaders}
            >
              <option value="">Sin filtro de fecha</option>
              {headers.map((header) => (
                <option key={header} value={header}>
                  {header}
                </option>
              ))}
            </Select>
          </div>

          {rules.dateFilter?.column && (
            <>
              <div className="sm:col-span-2">
                <Label htmlFor="cleaning-date-format">Formato de fecha</Label>
                <Select
                  id="cleaning-date-format"
                  value={rules.dateFilter.dateFormat ?? 'auto'}
                  onChange={(event) => {
                    const dateFormat = event.target.value as DateFormat
                    onChange((previous) => ({
                      ...previous,
                      dateFilter: previous.dateFilter
                        ? { ...previous.dateFilter, dateFormat }
                        : undefined,
                    }))
                  }}
                  className="mt-1"
                >
                  {Object.entries(DATE_FORMAT_LABELS).map(([value, label]) => (
                    <option key={value} value={value}>
                      {label}
                    </option>
                  ))}
                </Select>
              </div>

              <div>
                <Label htmlFor="cleaning-start-date">Desde</Label>
                <Input
                  id="cleaning-start-date"
                  type="date"
                  value={rules.dateFilter.startDate ?? ''}
                  onChange={(event) =>
                    onChange((previous) => ({
                      ...previous,
                      dateFilter: previous.dateFilter
                        ? { ...previous.dateFilter, startDate: event.target.value || undefined }
                        : undefined,
                    }))
                  }
                  className="mt-1"
                />
              </div>

              <div>
                <Label htmlFor="cleaning-end-date">Hasta</Label>
                <Input
                  id="cleaning-end-date"
                  type="date"
                  value={rules.dateFilter.endDate ?? ''}
                  onChange={(event) =>
                    onChange((previous) => ({
                      ...previous,
                      dateFilter: previous.dateFilter
                        ? { ...previous.dateFilter, endDate: event.target.value || undefined }
                        : undefined,
                    }))
                  }
                  className="mt-1"
                />
              </div>

              <div className="sm:col-span-2">
                <Label htmlFor="cleaning-invalid-dates">Fechas vacías o no reconocidas</Label>
                <Select
                  id="cleaning-invalid-dates"
                  value={rules.invalidDatePolicy ?? 'keep'}
                  onChange={(event) =>
                    onChange((previous) => ({
                      ...previous,
                      invalidDatePolicy: event.target.value as 'keep' | 'exclude',
                    }))
                  }
                  className="mt-1"
                >
                  <option value="keep">Conservar el registro</option>
                  <option value="exclude">Excluir el registro</option>
                </Select>
              </div>
            </>
          )}
        </div>
      </CleaningRuleSection>

      <CleaningRuleSection
        icon={CopyX}
        title="Registros duplicados"
        description="Elige las columnas que identifican un registro único."
        active={selectedDedupColumns.length > 0}
      >
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="text-[11px] text-ink-500">
            {selectedDedupColumns.length > 0
              ? `${selectedDedupColumns.length} columna(s) seleccionada(s)`
              : 'Ninguna columna seleccionada'}
          </span>
          <div className="flex items-center gap-1">
            <Button
              variant="ghost"
              size="sm"
              disabled={headers.length === 0 || selectedDedupColumns.length === headers.length}
              onClick={() =>
                onChange((previous) => ({
                  ...previous,
                  deduplication: {
                    columns: [...headers],
                    keep: previous.deduplication?.keep ?? 'first',
                    ignoreEmptyKeys: previous.deduplication?.ignoreEmptyKeys ?? true,
                  },
                }))
              }
            >
              Todas
            </Button>
            <Button
              variant="ghost"
              size="sm"
              disabled={selectedDedupColumns.length === 0}
              onClick={() => onChange((previous) => ({ ...previous, deduplication: undefined }))}
            >
              Ninguna
            </Button>
          </div>
        </div>

        <div className="flex max-h-32 flex-wrap gap-1.5 overflow-y-auto rounded-md border border-line p-2">
          {loadingHeaders && headers.length === 0 && (
            <span className="text-[11px] text-ink-500">Leyendo columnas…</span>
          )}
          {!loadingHeaders && headers.length === 0 && (
            <span className="text-[11px] text-ink-500">No se encontraron columnas.</span>
          )}
          {headers.map((header) => {
            const isSelected = selectedDedupColumns.includes(header)
            return (
              <button
                key={header}
                type="button"
                aria-pressed={isSelected}
                onClick={() => toggleDedupColumn(header)}
                className={cn(
                  'rounded-md border px-2 py-1 text-[11px] font-medium transition-colors',
                  isSelected
                    ? 'border-signal-300 bg-signal-50 text-signal-700'
                    : 'border-line bg-surface text-ink-600 hover:border-line-strong'
                )}
              >
                {header}
              </button>
            )
          })}
        </div>

        {rules.deduplication && rules.deduplication.columns.length > 0 && (
          <div className="flex flex-wrap items-end justify-between gap-3">
            <div>
              <Label htmlFor="dedup-keep">Conservar</Label>
              <Select
                id="dedup-keep"
                value={rules.deduplication.keep}
                onChange={(event) =>
                  onChange((previous) => ({
                    ...previous,
                    deduplication: previous.deduplication
                      ? {
                          ...previous.deduplication,
                          keep: event.target.value as 'first' | 'last',
                        }
                      : undefined,
                  }))
                }
                className="mt-1 w-48"
              >
                <option value="first">El primer registro</option>
                <option value="last">El último registro</option>
              </Select>
            </div>
            <label className="flex items-center gap-2 text-[11px] text-ink-600">
              <Checkbox
                checked={rules.deduplication.ignoreEmptyKeys ?? true}
                onCheckedChange={(checked) =>
                  onChange((previous) => ({
                    ...previous,
                    deduplication: previous.deduplication
                      ? { ...previous.deduplication, ignoreEmptyKeys: checked === true }
                      : undefined,
                  }))
                }
              />
              No agrupar claves vacías
            </label>
          </div>
        )}
      </CleaningRuleSection>

      <CleaningRuleSection
        icon={Filter}
        title="Excluir por estatus"
        description="Quita registros según las categorías comerciales configuradas."
        active={excludedStatuses.length > 0}
      >
        <div className="flex flex-wrap gap-1.5">
          {statusOptions.map((status) => {
            const isExcluded = excludedStatuses.includes(status.matchValue)
            return (
              <button
                key={status.key}
                type="button"
                aria-pressed={isExcluded}
                title={
                  status.matchValue === ''
                    ? 'Registros sin estatus informado'
                    : `Estatus «${status.displayName}»`
                }
                onClick={() => toggleExcludedStatus(status.matchValue)}
                className={cn(
                  'inline-flex items-center gap-1.5 rounded-md border px-2 py-1 text-[11px] font-medium transition-colors',
                  isExcluded
                    ? 'border-red-300 bg-red-50 text-red-800'
                    : 'border-line bg-surface text-ink-600 hover:border-line-strong'
                )}
              >
                <span
                  className="size-1.5 rounded-full"
                  style={{ backgroundColor: status.colorHex }}
                  aria-hidden="true"
                />
                {status.displayName}
                <span className="font-mono text-[9px] opacity-60" aria-hidden="true">
                  {isExcluded ? '−' : '+'}
                </span>
              </button>
            )
          })}
        </div>

        {statusColumnName ? (
          <p className="flex items-center gap-1.5 text-[10.5px] text-ink-500">
            <CheckCircle2 className="size-3.5 text-signal-600" />
            Columna detectada: <span className="font-mono">{statusColumnName}</span>
          </p>
        ) : (
          headers.length > 0 && (
            <p className="flex items-start gap-1.5 rounded-md border border-amber-200 bg-amber-50 p-2 text-[11px] leading-4 text-amber-800">
              <AlertTriangle className="mt-0.5 size-3.5 shrink-0" />
              Este archivo no tiene una columna de estatus reconocida. La regla se guardará, pero
              no se aplicará a este CSV.
            </p>
          )
        )}
      </CleaningRuleSection>

      <CleaningRuleSection
        icon={CheckCircle2}
        title="Saneamiento"
        description="Ajustes generales que no eliminan registros por sí solos."
        active={
          rules.normalizeWhitespace || rules.excludeEmptyRows || Boolean(rules.excludeInvalidRows)
        }
      >
        <label className="flex items-start gap-2.5 text-xs text-ink-700">
          <Checkbox
            className="mt-0.5"
            checked={rules.normalizeWhitespace}
            onCheckedChange={(checked) =>
              onChange((previous) => ({ ...previous, normalizeWhitespace: checked === true }))
            }
          />
          <span>
            Normalizar espacios
            <span className="block text-[11px] text-ink-500">
              Recorta márgenes y colapsa espacios repetidos sin cambiar mayúsculas.
            </span>
          </span>
        </label>

        <label className="flex items-start gap-2.5 text-xs text-ink-700">
          <Checkbox
            className="mt-0.5"
            checked={rules.excludeEmptyRows}
            onCheckedChange={(checked) =>
              onChange((previous) => ({ ...previous, excludeEmptyRows: checked === true }))
            }
          />
          <span>
            Excluir filas vacías
            <span className="block text-[11px] text-ink-500">
              Descarta registros sin ningún valor.
            </span>
          </span>
        </label>

        <label className="flex items-start gap-2.5 text-xs text-ink-700">
          <Checkbox
            className="mt-0.5"
            checked={rules.excludeInvalidRows ?? false}
            onCheckedChange={(checked) =>
              onChange((previous) => ({ ...previous, excludeInvalidRows: checked === true }))
            }
          />
          <span>
            Excluir filas incompletas
            <span className="block text-[11px] text-ink-500">
              Filas con menos columnas que el encabezado.
            </span>
          </span>
        </label>
      </CleaningRuleSection>
    </div>
  )
}
