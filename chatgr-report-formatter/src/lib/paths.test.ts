import { describe, expect, it } from 'vitest'
import { isCustomExportPath, isSamePath } from './paths'

describe('isSamePath', () => {
  it('ignores trailing separators', () => {
    expect(
      isSamePath('/home/ana/Documentos/', '/home/ana/Documentos')
    ).toBe(true)
    expect(
      isSamePath(
        'C:\\Users\\Ana\\Documents\\',
        'C:/Users/Ana/Documents'
      )
    ).toBe(true)
  })

  it('compares Windows paths case-insensitively', () => {
    expect(isSamePath('C:\\Users\\Ana\\Documents', 'c:/users/ana/documents')).toBe(true)
  })

  it('keeps Unix paths case-sensitive', () => {
    expect(isSamePath('/home/ana/Documentos', '/home/ana/documentos')).toBe(false)
  })

  it('returns false for empty values', () => {
    expect(isSamePath('', '/home/ana')).toBe(false)
    expect(isSamePath('/home/ana', '   ')).toBe(false)
  })
})

describe('isCustomExportPath', () => {
  it('is false when the current path matches the suggested one', () => {
    expect(
      isCustomExportPath(
        '/home/ana/Documentos',
        '/home/ana/Documentos/'
      )
    ).toBe(false)
  })

  it('is true when the current path differs from the suggested one', () => {
    expect(isCustomExportPath('/home/ana/Ventas', '/home/ana/Documentos')).toBe(
      true
    )
  })

  it('is false when either path is empty', () => {
    expect(isCustomExportPath('', '/home/ana/Documentos')).toBe(false)
    expect(isCustomExportPath('/home/ana/Ventas', '')).toBe(false)
  })
})
