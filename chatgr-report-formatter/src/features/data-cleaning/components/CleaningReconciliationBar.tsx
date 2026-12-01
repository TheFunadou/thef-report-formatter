import React from 'react'
import { cn } from '../../../lib/utils'

interface CleaningReconciliationBarProps {
  total: number
  kept: number
  excluded: number
  className?: string
}

function percentage(value: number, total: number): number {
  if (total <= 0) return 0
  return Math.round((value / total) * 100)
}

export const CleaningReconciliationBar: React.FC<CleaningReconciliationBarProps> = ({
  total,
  kept,
  excluded,
  className,
}) => {
  const keptPercentage = percentage(kept, total)
  const excludedPercentage = percentage(excluded, total)

  return (
    <div className={cn('space-y-2.5', className)}>
      <div
        className="flex h-2.5 overflow-hidden rounded-full bg-line"
        role="img"
        aria-label={`${kept} registros conservados y ${excluded} excluidos de ${total}`}
      >
        <span
          className="h-full bg-signal-500 transition-[width] duration-300"
          style={{ width: `${keptPercentage}%` }}
        />
        <span
          className="h-full bg-red-400 transition-[width] duration-300"
          style={{ width: `${excludedPercentage}%` }}
        />
      </div>

      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 text-[11px]">
        <span className="inline-flex items-center gap-1.5 text-ink-600">
          <span className="size-1.5 rounded-full bg-signal-500" aria-hidden="true" />
          Conservadas
          <strong className="tnum font-semibold text-ink-800">{kept}</strong>
          <span className="text-ink-500">({keptPercentage}%)</span>
        </span>
        <span className="inline-flex items-center gap-1.5 text-ink-600">
          <span className="size-1.5 rounded-full bg-red-400" aria-hidden="true" />
          Excluidas
          <strong className="tnum font-semibold text-ink-800">{excluded}</strong>
          <span className="text-ink-500">({excludedPercentage}%)</span>
        </span>
      </div>
    </div>
  )
}
