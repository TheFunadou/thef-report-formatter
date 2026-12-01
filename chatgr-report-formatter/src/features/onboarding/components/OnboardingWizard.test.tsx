import { beforeEach, describe, expect, it, vi } from 'vitest'
import { render, screen, fireEvent, waitFor } from '@testing-library/react'
import { OnboardingWizard } from './OnboardingWizard'
import { clearMockCommands, registerMockCommand } from '../../../lib/tauri'
import {
  DEFAULT_MEDIUM_CATEGORIES,
  DEFAULT_PRIORITY_CATEGORIES,
  DEFAULT_SOURCE_CATEGORIES,
  DEFAULT_STATUS_CATEGORIES,
} from '../../../constants/defaultDimensions'

const themeProps = {
  theme: 'light' as const,
  onToggleTheme: vi.fn(),
}

function renderWizard(onComplete = vi.fn()) {
  render(
    <OnboardingWizard
      suggestedExportPath="C:/Users/Ana/Documents"
      onComplete={onComplete}
      {...themeProps}
    />
  )
  return onComplete
}

async function enterCustomSetup() {
  fireEvent.click(screen.getByRole('radio', { name: /Configuración personalizada/i }))
  fireEvent.click(screen.getByRole('button', { name: /Continuar/i }))
  expect(await screen.findByText(/Paso 1 de 6/i)).toBeInTheDocument()
}

describe('OnboardingWizard', () => {
  beforeEach(() => {
    clearMockCommands()
    registerMockCommand('validate_export_folder', () => undefined)
  })

  it('opens on the welcome screen with both setup paths and a Continue button', () => {
    renderWizard()

    expect(screen.getByText(/¿Cómo quieres continuar\?/i)).toBeInTheDocument()
    expect(screen.getByRole('radio', { name: /Configuración rápida/i })).toHaveTextContent(
      'Recomendada'
    )
    expect(
      screen.getByRole('radio', { name: /Configuración personalizada/i })
    ).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /Continuar/i })).toBeInTheDocument()
    expect(screen.getByText(/Sin cuentas, sin servidores/i)).toBeInTheDocument()
    expect(screen.queryByText(/Paso 1 de 6/i)).not.toBeInTheDocument()
  })

  it('completes the quick setup with factory values and the suggested folder', async () => {
    const handleComplete = renderWizard()

    fireEvent.click(screen.getByRole('radio', { name: /Configuración rápida/i }))
    fireEvent.click(screen.getByRole('button', { name: /Continuar/i }))

    await waitFor(() => expect(handleComplete).toHaveBeenCalledTimes(1))
    expect(handleComplete).toHaveBeenCalledWith({
      exportPath: 'C:/Users/Ana/Documents',
      statuses: DEFAULT_STATUS_CATEGORIES,
      priorities: DEFAULT_PRIORITY_CATEGORIES,
      sources: DEFAULT_SOURCE_CATEGORIES,
      mediums: DEFAULT_MEDIUM_CATEGORIES,
    })
  })

  it('stays on the welcome screen and explains folder errors in quick setup', async () => {
    registerMockCommand('validate_export_folder', () => {
      throw 'La carpeta no permite escribir archivos.'
    })
    const handleComplete = renderWizard()

    fireEvent.click(screen.getByRole('button', { name: /Continuar/i }))

    expect(
      await screen.findByText(/La carpeta no permite escribir archivos/i)
    ).toBeInTheDocument()
    expect(handleComplete).not.toHaveBeenCalled()
    expect(screen.getByRole('button', { name: /^Elegir carpeta$/i })).toBeInTheDocument()
    expect(screen.getByText(/¿Cómo quieres continuar\?/i)).toBeInTheDocument()
  })

  it('opens the custom wizard and navigates through all six steps to completion', async () => {
    const handleComplete = renderWizard()
    await enterCustomSetup()

    for (let step = 1; step < 6; step += 1) {
      fireEvent.click(screen.getByRole('button', { name: /Siguiente/i }))
      expect(await screen.findByText(new RegExp(`Paso ${step + 1} de 6`, 'i'))).toBeInTheDocument()
    }

    expect(screen.getByText(/¡Todo listo para comenzar!/i)).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /Finalizar y entrar a Inicio/i }))

    await waitFor(() => expect(handleComplete).toHaveBeenCalledTimes(1))
    expect(handleComplete.mock.calls[0][0]).toMatchObject({
      exportPath: 'C:/Users/Ana/Documents',
    })
  })

  it('supports going back and returning to the welcome screen', async () => {
    renderWizard()
    await enterCustomSetup()

    fireEvent.click(screen.getByRole('button', { name: /Siguiente/i }))
    expect(await screen.findByText(/Paso 2 de 6/i)).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /Anterior/i }))
    expect(screen.getByText(/Paso 1 de 6/i)).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /Cambiar tipo de configuración/i }))
    expect(screen.getByText(/¿Cómo quieres continuar\?/i)).toBeInTheDocument()
  })

  it('blocks the custom wizard when there is no export folder', async () => {
    const handleComplete = vi.fn()
    render(
      <OnboardingWizard
        suggestedExportPath=""
        initialExportPath=""
        onComplete={handleComplete}
        {...themeProps}
      />
    )
    await enterCustomSetup()

    fireEvent.click(screen.getByRole('button', { name: /Siguiente/i }))

    expect(await screen.findByText(/Elige una carpeta de exportación/i)).toBeInTheDocument()
    expect(screen.getByText(/Paso 1 de 6/i)).toBeInTheDocument()
    expect(handleComplete).not.toHaveBeenCalled()
  })

  it('blocks advancing from Step 1 when export folder validation fails', async () => {
    registerMockCommand('validate_export_folder', () => {
      throw 'La carpeta no permite escribir archivos.'
    })
    renderWizard()
    await enterCustomSetup()

    fireEvent.click(screen.getByRole('button', { name: /Siguiente/i }))

    expect(
      await screen.findByText(/La carpeta no permite escribir archivos/i)
    ).toBeInTheDocument()
    expect(screen.getByText(/Paso 1 de 6/i)).toBeInTheDocument()
  })

  it('allows adding and editing statuses without exposing hex codes in view mode', async () => {
    renderWizard()
    await enterCustomSetup()

    fireEvent.click(screen.getByRole('button', { name: /Siguiente/i }))

    expect(
      await screen.findByRole('columnheader', { name: /^Estatus$/i })
    ).toBeInTheDocument()
    expect(screen.getByText('Agregar nuevo estatus')).toBeInTheDocument()
    expect(screen.getByText('Compra')).toBeInTheDocument()
    expect(screen.queryByText('#22C55E')).not.toBeInTheDocument()
    const viewSwatch = screen.getByLabelText('Color de Compra')
    expect(viewSwatch.tagName).toBe('SPAN')
    expect(viewSwatch).toHaveClass('rounded-full')

    fireEvent.click(screen.getByRole('button', { name: 'Editar Compra' }))
    expect(screen.getByLabelText('Color de Compra').tagName).toBe('INPUT')
    fireEvent.click(screen.getByRole('button', { name: 'Cancelar edición' }))
    expect(screen.getByLabelText('Color de Compra').tagName).toBe('SPAN')

    const input = screen.getByPlaceholderText(/Nombre del estatus/i)
    fireEvent.change(input, { target: { value: 'Ganado VIP' } })
    fireEvent.click(screen.getByRole('button', { name: /Agregar/i }))

    expect(screen.getByText('Ganado VIP')).toBeInTheDocument()
  })
})
