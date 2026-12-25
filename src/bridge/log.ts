import { invoke } from '@tauri-apps/api/core'

/** 前端日志统一走 bridge 转发到 Rust 日志（沿用 talkie 的做法）。 */
export async function log(level: 'info' | 'warn' | 'error' | 'debug', message: string): Promise<void> {
  try {
    await invoke<void>('log', { level, message })
  } catch {
    // Tauri 环境外（如 vitest / 浏览器预览）静默降级
    if (level === 'error') console.error(message)
  }
}
