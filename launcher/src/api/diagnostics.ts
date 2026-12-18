import { invoke } from '@tauri-apps/api/core'
import type { Config, LogLine, ProcessStatus } from '../types'

export interface Crash {
  id: string
  /** Unsigned process status, or null when the OS supplied no exit code. */
  exitCode: number | null
  faultingModule: string | null
  likelyCause: string
  nextSteps: string[]
  confidence: 'likely' | 'unknown'
}

/** Payload of process-status. Only unsuccessful, uncancelled Play exits have a card. */
export interface DiagnosticStatus extends ProcessStatus {
  crash: Crash | null
}

/** process-log emits batches. source remains stdout, stderr or launcher. */
export interface DiagnosticLogLine extends LogLine {
  category: 'launcher' | 'game' | 'shaders'
  level: 'info' | 'warn' | 'error'
}

export function buildDiagnostics(config: Config, linesPerSource = 40): Promise<string> {
  return invoke<string>('build_diagnostics', { config, linesPerSource })
}

/** Call from Copy diagnostics or Copy report. Surface clipboard failures to the user. */
export async function copyDiagnostics(config: Config, linesPerSource = 40): Promise<void> {
  await navigator.clipboard.writeText(await buildDiagnostics(config, linesPerSource))
}

/** Fireball: writes one redacted ZIP for a bug report and opens its folder. Returns the file path. */
export function saveReport(config: Config): Promise<string> {
  return invoke<string>('save_report', { config })
}

export function reportIssue(): Promise<void> {
  return invoke<void>('open_link', { name: 'report-issue' })
}
