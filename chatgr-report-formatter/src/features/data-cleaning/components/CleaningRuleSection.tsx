import React from 'react'
import type { LucideIcon } from 'lucide-react'
import { Badge } from '../../../components/ui/badge'
import { cn } from '../../../lib/utils'

interface CleaningRuleSectionProps {
  icon: LucideIcon
  title: string
  description?: string
  active?: boolean
  children: React.ReactNode
  className?: string
}

export const CleaningRuleSection: React.FC<CleaningRuleSectionProps> = ({
  icon: Icon,
  title,
  description,
  active = false,
  children,
  className,
}) => (
  <section className={cn('rounded-xl border border-line bg-surface', className)}>
    <header className="flex items-start justify-between gap-3 border-b border-line px-4 py-3">
      <div className="flex min-w-0 items-start gap-2.5">
        <span className="mt-0.5 flex size-7 shrink-0 items-center justify-center rounded-md bg-paper text-signal-700">
          <Icon className="size-4" strokeWidth={1.8} />
        </span>
        <div className="min-w-0">
          <h3 className="text-[13px] font-semibold leading-5 text-ink-900">{title}</h3>
          {description && (
            <p className="mt-0.5 text-[11px] leading-4 text-ink-500">{description}</p>
          )}
        </div>
      </div>
      {active && (
        <Badge tone="signal" className="shrink-0">
          Activa
        </Badge>
      )}
    </header>
    <div className="space-y-3 p-4">{children}</div>
  </section>
)
