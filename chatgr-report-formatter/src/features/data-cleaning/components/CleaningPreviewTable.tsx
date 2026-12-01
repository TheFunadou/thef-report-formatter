import React from 'react'
import { TableProperties } from 'lucide-react'

interface CleaningPreviewTableProps {
  headers: string[]
  rows: string[][]
  emptyMessage?: string
  maxHeightClassName?: string
}

export const CleaningPreviewTable: React.FC<CleaningPreviewTableProps> = ({
  headers,
  rows,
  emptyMessage = 'No quedaron filas con las reglas actuales.',
  maxHeightClassName = 'max-h-64',
}) => {
  if (rows.length === 0) {
    return (
      <div className="flex items-center gap-2 rounded-lg border border-dashed border-line-strong bg-surface px-3 py-4 text-[11px] text-ink-500">
        <TableProperties className="size-4 shrink-0" />
        {emptyMessage}
      </div>
    )
  }

  return (
    <div
      className={`overflow-auto rounded-lg border border-line bg-surface ${maxHeightClassName}`}
    >
      <table className="w-full min-w-[34rem] border-collapse text-left">
        <thead className="sticky top-0 z-10 bg-paper">
          <tr>
            <th className="w-10 border-b border-line px-2 py-1.5 text-center text-[10px] font-semibold text-ink-500">
              #
            </th>
            {headers.map((header, index) => (
              <th
                key={`${header}-${index}`}
                className="whitespace-nowrap border-b border-l border-line px-2 py-1.5 text-[10px] font-semibold text-ink-600"
              >
                {header || <span className="italic text-ink-500">Sin encabezado</span>}
              </th>
            ))}
          </tr>
        </thead>
        <tbody className="divide-y divide-line/70">
          {rows.map((row, rowIndex) => (
            <tr key={rowIndex} className="transition-colors hover:bg-paper/50">
              <td className="select-none bg-paper/30 px-2 py-1.5 text-center font-mono text-[10px] text-ink-500">
                {rowIndex + 1}
              </td>
              {headers.map((_, cellIndex) => (
                <td
                  key={cellIndex}
                  className="max-w-44 truncate px-2 py-1.5 font-mono text-[10.5px] text-ink-700"
                  title={row[cellIndex] || ''}
                >
                  {row[cellIndex] || <span className="italic text-ink-500/50">vacío</span>}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}
