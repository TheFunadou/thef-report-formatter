import React from 'react'
import { Moon, Sun } from 'lucide-react'
import { cn } from '../../lib/utils'
import type { Theme } from '../../lib/theme'

interface ThemeToggleProps {
  theme: Theme
  onToggle: () => void
  variant?: 'sidebar' | 'standalone'
  collapsed?: boolean
  className?: string
}

/**
 * Accessible light/dark switch shared by the sidebar and the welcome screen.
 * The label always states the action, and the icon is never the only signal.
 */
export const ThemeToggle: React.FC<ThemeToggleProps> = ({
  theme,
  onToggle,
  variant = 'standalone',
  collapsed = false,
  className,
}) => {
  const isDark = theme === 'dark'
  const label = isDark ? 'Cambiar a modo claro' : 'Cambiar a modo oscuro'
  const Icon = isDark ? Sun : Moon

  if (variant === 'sidebar') {
    return (
      <button
        type="button"
        onClick={onToggle}
        aria-pressed={isDark}
        aria-label={label}
        title={label}
        className={cn(
          'flex w-full items-center gap-2.5 rounded-md px-2.5 py-2 text-[12px] text-white/60 transition-colors hover:bg-white/[0.06] hover:text-white',
          collapsed && 'justify-center px-0',
          className
        )}
      >
        <Icon className="size-4 shrink-0" strokeWidth={1.8} />
        {!collapsed && <span>{isDark ? 'Modo claro' : 'Modo oscuro'}</span>}
      </button>
    )
  }

  return (
    <button
      type="button"
      onClick={onToggle}
      aria-pressed={isDark}
      aria-label={label}
      title={label}
      className={cn(
        'flex size-9 items-center justify-center rounded-lg border border-line bg-surface text-ink-600 transition-colors hover:border-ink-500/50 hover:text-ink-900',
        className
      )}
    >
      <Icon className="size-4" strokeWidth={1.8} />
    </button>
  )
}
