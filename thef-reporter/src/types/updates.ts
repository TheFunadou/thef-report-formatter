export type UpdatePlatform = 'linux' | 'windows' | 'macos' | 'other'

export interface UpdatePreferences {
  autoCheck: boolean
  lastCheckedAt: string | null
}

export interface UpdateContext {
  currentVersion: string
  canAutoInstall: boolean
  supportMessage: string | null
  releaseUrl: string
  isDev: boolean
  platform: UpdatePlatform
}

export interface UpdateInfo {
  currentVersion: string
  version: string
  date?: string
  body?: string
}

export interface UpdateProgress {
  downloaded: number
  total?: number
}

export interface UpdateHandle {
  info: UpdateInfo
  downloadAndInstall: (onProgress: (progress: UpdateProgress) => void) => Promise<void>
  close: () => Promise<void>
}

export type UpdateErrorScope = 'init' | 'check' | 'download'

export interface UpdateError {
  scope: UpdateErrorScope
  message: string
  detail?: string
  background: boolean
}

export type UpdateCheckTrigger = 'auto' | 'manual'

export interface UpdateStatusSummary {
  status: 'idle' | 'checking' | 'available' | 'downloading' | 'ready' | 'up-to-date'
  installedVersion: string
  availableVersion: string | null
  progressPercent: number | null
}
