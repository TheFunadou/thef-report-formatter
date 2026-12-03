import { useContext } from 'react'
import { UpdatesContext, type UpdatesContextValue } from './UpdatesProvider'

export function useUpdates(): UpdatesContextValue {
  const value = useContext(UpdatesContext)
  if (!value) {
    throw new Error('useUpdates debe usarse dentro de UpdatesProvider.')
  }
  return value
}
