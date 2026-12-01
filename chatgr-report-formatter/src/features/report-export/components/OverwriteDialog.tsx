import React from 'react'
import { FileWarning } from 'lucide-react'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '../../../components/ui/dialog'
import { Button } from '../../../components/ui/button'

interface OverwriteDialogProps {
  open: boolean
  fileName: string
  suggestedName: string
  onReplace: () => void
  onUseAlternative: (name: string) => void
  onCancel: () => void
}

/**
 * Three-way decision for an existing output file. The backend never overwrites
 * unless the user explicitly chooses "Reemplazar".
 */
export const OverwriteDialog: React.FC<OverwriteDialogProps> = ({
  open,
  fileName,
  suggestedName,
  onReplace,
  onUseAlternative,
  onCancel,
}) => (
  <Dialog open={open} onOpenChange={(next) => !next && onCancel()}>
    <DialogContent size="sm">
      <DialogHeader>
        <div className="flex items-start gap-3">
          <span className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-amber-50 text-amber-700">
            <FileWarning className="size-4" />
          </span>
          <div>
            <DialogTitle>El archivo ya existe</DialogTitle>
            <DialogDescription className="mt-1 whitespace-pre-line">
              {`Ya existe «${fileName}» en la carpeta de exportación.\n\nPuedes reemplazarlo o guardar el reporte como «${suggestedName}».`}
            </DialogDescription>
          </div>
        </div>
      </DialogHeader>
      <DialogFooter className="justify-end">
        <Button variant="secondary" onClick={onCancel}>
          Cancelar
        </Button>
        <Button variant="primary" onClick={() => onUseAlternative(suggestedName)}>
          Usar nombre alternativo
        </Button>
        <Button variant="danger" onClick={onReplace}>
          Reemplazar
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
)
