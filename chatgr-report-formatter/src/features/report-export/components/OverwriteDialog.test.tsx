import { describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen } from '@testing-library/react'
import { OverwriteDialog } from './OverwriteDialog'

describe('OverwriteDialog', () => {
  function renderDialog() {
    const onReplace = vi.fn()
    const onUseAlternative = vi.fn()
    const onCancel = vi.fn()

    render(
      <OverwriteDialog
        open
        fileName="reporte.xlsx"
        suggestedName="reporte (1).xlsx"
        onReplace={onReplace}
        onUseAlternative={onUseAlternative}
        onCancel={onCancel}
      />
    )

    return { onReplace, onUseAlternative, onCancel }
  }

  it('shows the existing and suggested names', () => {
    renderDialog()
    expect(screen.getByText(/El archivo ya existe/i)).toBeInTheDocument()
    expect(screen.getByText(/reporte\.xlsx/i)).toBeInTheDocument()
    expect(screen.getByText(/reporte \(1\)\.xlsx/i)).toBeInTheDocument()
  })

  it('calls the selected action', () => {
    const { onReplace, onUseAlternative, onCancel } = renderDialog()

    fireEvent.click(screen.getByRole('button', { name: /Usar nombre alternativo/i }))
    expect(onUseAlternative).toHaveBeenCalledWith('reporte (1).xlsx')

    fireEvent.click(screen.getByRole('button', { name: /^Reemplazar$/i }))
    expect(onReplace).toHaveBeenCalledTimes(1)

    fireEvent.click(screen.getByRole('button', { name: /Cancelar/i }))
    expect(onCancel).toHaveBeenCalledTimes(1)
  })
})
