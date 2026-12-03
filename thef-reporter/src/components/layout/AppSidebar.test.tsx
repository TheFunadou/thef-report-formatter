import { describe, it, expect, vi } from 'vitest'
import { render, screen, fireEvent } from '@testing-library/react'
import { AppSidebar } from './AppSidebar'

describe('AppSidebar', () => {
  it('renders navigation items with labels and descriptions in Mexican Spanish', () => {
    render(
      <AppSidebar
        activeSection="home"
        onSelectSection={vi.fn()}
        isCollapsed={false}
        onToggleCollapse={vi.fn()}
        theme="light"
        onToggleTheme={vi.fn()}
      />
    )

    expect(screen.getByText('Inicio')).toBeInTheDocument()
    expect(screen.getByText('Importar y procesar CSV')).toBeInTheDocument()
    expect(screen.getByText('Biblioteca')).toBeInTheDocument()
    expect(screen.getByText('Configuración')).toBeInTheDocument()
    expect(screen.getByText('Datos 100% locales')).toBeInTheDocument()
  })

  it('triggers onSelectSection when a section is clicked', () => {
    const handleSelect = vi.fn()
    render(
      <AppSidebar
        activeSection="home"
        onSelectSection={handleSelect}
        isCollapsed={false}
        onToggleCollapse={vi.fn()}
        theme="light"
        onToggleTheme={vi.fn()}
      />
    )

    fireEvent.click(screen.getByRole('button', { name: /Configuración/i }))
    expect(handleSelect).toHaveBeenCalledWith('settings')
  })

  it('toggles collapse state when button is clicked', () => {
    const handleToggle = vi.fn()
    render(
      <AppSidebar
        activeSection="home"
        onSelectSection={vi.fn()}
        isCollapsed={false}
        onToggleCollapse={handleToggle}
        theme="light"
        onToggleTheme={vi.fn()}
      />
    )

    fireEvent.click(screen.getByRole('button', { name: /Colapsar barra lateral/i }))
    expect(handleToggle).toHaveBeenCalledTimes(1)
  })

  it('exposes an accessible theme toggle', () => {
    const handleToggleTheme = vi.fn()
    render(
      <AppSidebar
        activeSection="home"
        onSelectSection={vi.fn()}
        isCollapsed={false}
        onToggleCollapse={vi.fn()}
        theme="light"
        onToggleTheme={handleToggleTheme}
      />
    )

    const toggle = screen.getByRole('button', { name: /Cambiar a modo oscuro/i })
    expect(toggle).toHaveAttribute('aria-pressed', 'false')
    fireEvent.click(toggle)
    expect(handleToggleTheme).toHaveBeenCalledTimes(1)
  })

  it('keeps the theme toggle when the sidebar is collapsed', () => {
    render(
      <AppSidebar
        activeSection="home"
        onSelectSection={vi.fn()}
        isCollapsed
        onToggleCollapse={vi.fn()}
        theme="dark"
        onToggleTheme={vi.fn()}
      />
    )

    const toggle = screen.getByRole('button', { name: /Cambiar a modo claro/i })
    expect(toggle).toHaveAttribute('aria-pressed', 'true')
  })

  it('shows the available update and navigates to the updates section', () => {
    const handleSelect = vi.fn()
    render(
      <AppSidebar
        activeSection="home"
        onSelectSection={handleSelect}
        isCollapsed={false}
        onToggleCollapse={vi.fn()}
        theme="light"
        onToggleTheme={vi.fn()}
        updateStatus={{
          status: 'available',
          installedVersion: '1.1.0',
          availableVersion: '1.2.0',
          progressPercent: null,
        }}
      />
    )

    expect(screen.getByText('Actualización v1.2.0')).toBeInTheDocument()
    expect(screen.getByText('Disponible para instalar')).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /Actualización v1.2.0/i }))
    expect(handleSelect).toHaveBeenCalledWith('updates')
  })

  it('exposes the updates section with a title when collapsed', () => {
    render(
      <AppSidebar
        activeSection="updates"
        onSelectSection={vi.fn()}
        isCollapsed
        onToggleCollapse={vi.fn()}
        theme="light"
        onToggleTheme={vi.fn()}
        updateStatus={{
          status: 'ready',
          installedVersion: '1.1.0',
          availableVersion: '1.2.0',
          progressPercent: null,
        }}
      />
    )

    const button = screen.getByRole('button', { name: /Actualizaciones/i })
    expect(button).toHaveAttribute('title', 'Actualizaciones')
    expect(button).toHaveAttribute('aria-current', 'page')
  })
})
