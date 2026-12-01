/**
 * Normalizes a filesystem path for display-level comparison.
 *
 * It trims whitespace, removes trailing separators and unifies separators so
 * paths returned by different dialogs can be compared consistently. It does
 * not resolve symlinks or relative segments.
 */
function normalizePath(path: string): string {
  return path.trim().replace(/[\\/]+$/, '').replace(/\\/g, '/')
}

/**
 * Compares two filesystem paths without touching the disk.
 *
 * Windows paths (drive-letter style) are compared case-insensitively because
 * the filesystem is case-insensitive there. Unix paths stay case-sensitive.
 */
export function isSamePath(a: string, b: string): boolean {
  const left = normalizePath(a)
  const right = normalizePath(b)

  if (!left || !right) return false

  const windowsStyle = /^[a-zA-Z]:\//.test(left) || /^[a-zA-Z]:\//.test(right)
  return windowsStyle ? left.toLowerCase() === right.toLowerCase() : left === right
}

/**
 * Returns true only when both paths are known and the current export folder
 * differs from the suggested OS default.
 */
export function isCustomExportPath(current: string, suggested: string): boolean {
  return Boolean(current && suggested && !isSamePath(current, suggested))
}
