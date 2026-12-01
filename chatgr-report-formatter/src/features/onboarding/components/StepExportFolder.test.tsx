import { beforeEach, describe, expect, it } from 'vitest'
import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { useState } from 'react'
import { StepExportFolder } from './StepExportFolder'
import { clearMockCommands, registerMockCommand } from '../../../lib/tauri'

const SUGGESTED = '/home/ana/Documentos'

const Harness = ({ initialPath = SUGGESTED }: { initialPath?: string }) => {
  const [path, setPath] = useState(initialPath)

  return (
    <StepExportFolder
      exportPath={path}
      suggestedExportPath={SUGGESTED}
      onSelectPath={setPath}
    />
  )
}

describe('StepExportFolder', () => {
  beforeEach(() => {
    clearMockCommands()
  })

  it('renders the Documents suggestion and the select folder action', () => {
    render(<Harness />)

    expect(screen.getByText('Documentos')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /Seleccionar carpeta/i })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Restablecer ruta$/ })).not.toBeInTheDocument()
  })

  it('keeps the previous selection when the native dialog is cancelled', async () => {
    registerMockCommand('pick_folder_dialog', () => null)
    registerMockCommand('validate_export_folder', () => undefined)

    render(<Harness initialPath="/home/ana/Ventas" />)

    fireEvent.click(screen.getByRole('button', { name: /Seleccionar carpeta/i }))

    await waitFor(() => {
      expect(screen.getByText('/home/ana/Ventas')).toBeInTheDocument()
    })
    expect(screen.getByRole('button', { name: /^Restablecer ruta$/ })).toBeInTheDocument()
  })

  it('updates the path and offers reset after choosing an alternate folder', async () => {
    registerMockCommand('pick_folder_dialog', () => '/home/ana/Ventas')
    registerMockCommand('validate_export_folder', () => undefined)

    render(<Harness />)

    fireEvent.click(screen.getByRole('button', { name: /Seleccionar carpeta/i }))

    await waitFor(() => {
      expect(screen.getByText('/home/ana/Ventas')).toBeInTheDocument()
    })
    expect(screen.getByRole('button', { name: /^Restablecer ruta$/ })).toBeInTheDocument()
  })

  it('restores the suggested folder and hides the reset action', async () => {
    registerMockCommand('validate_export_folder', () => undefined)

    render(<Harness initialPath="/home/ana/Ventas" />)

    fireEvent.click(screen.getByRole('button', { name: /^Restablecer ruta$/ }))

    await waitFor(() => {
      expect(screen.getByText(SUGGESTED)).toBeInTheDocument()
    })
    expect(screen.queryByRole('button', { name: /^Restablecer ruta$/ })).not.toBeInTheDocument()
  })

  it('shows the validation error and keeps the current path', async () => {
    registerMockCommand('pick_folder_dialog', () => '/ruta/sin/permisos')
    registerMockCommand('validate_export_folder', () => {
      throw 'No se puede escribir en la carpeta.'
    })

    render(<Harness />)

    fireEvent.click(screen.getByRole('button', { name: /Seleccionar carpeta/i }))

    await waitFor(() => {
      expect(screen.getByText('No se puede escribir en la carpeta.')).toBeInTheDocument()
    })
    expect(screen.getByText(SUGGESTED)).toBeInTheDocument()
  })
})
