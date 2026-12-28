declare global {
  interface Window {
    webkit?: {
      messageHandlers?: { sitehako?: { postMessage: (args: string[]) => Promise<string[]> } }
    }
    __TAURI__?: { core: { invoke: (cmd: string, data: unknown) => Promise<string[]> } }
  }
}
// Only the local development server issues a 32-byte session token.
// A fragment on a hosted demo must never trigger a request to its host.
export function createBridge(host: Window, source: Pick<Location, 'origin' | 'hash'>) {
  const tauri = host.__TAURI__
  const mac = host.webkit?.messageHandlers?.sitehako
  const token = /^http:\/\/127\.0\.0\.1:\d+$/.test(source.origin) && /^#[a-f0-9]{64}$/.test(source.hash)
    ? source.hash.slice(1)
    : ''
  const demo = !mac && !tauri && !token
  async function call(action: string, ...args: string[]): Promise<string[]> {
    if (tauri) return tauri.core.invoke('request', { action, args })
    if (mac) {
      const [result, ...data] = await mac.postMessage([action, ...args])
      if (result !== 'ok') throw data[0] || 'bridge'
      return data
    }
    if (demo) {
      if (action === 'config') return ['Downloads/SiteHako', 'true']
      if (action === 'list') return []
      throw 'bridge'
    }
    const res = await host.fetch('/request', {
      method: 'POST',
      headers: { 'x-session': token, 'Content-Type': 'application/json' },
      body: JSON.stringify({ action, args }),
      redirect: 'error',
    })
    if (!res.ok) throw 'bridge'
    const payload = await res.json()
    if (payload?.error) throw payload.error
    if (!Array.isArray(payload?.value) || !payload.value.every((v: unknown) => typeof v === 'string'))
      throw 'bridge'
    return payload.value
  }
  return { call, demo }
}

export const { call, demo } = createBridge(window, location)

export function normalized(input: string) {
  const s = input.trim()
  if (!s || s.length > 2048 || /[\s\x00-\x1f\x7f\\?#]/.test(s) || !/^https?:\/\/[^/]+/i.test(s))
    throw 'url'
  let u: URL
  try {
    u = new URL(s)
  } catch {
    throw 'url'
  }
  if (
    u.username ||
    u.password ||
    u.hostname.includes(':') ||
    u.port === '0' ||
    u.href.length > 2048 ||
    u.hostname.length > 253 ||
    u.hostname
      .split('.')
      .some((part) => !/^([a-z0-9]|[a-z0-9][a-z0-9-]{0,61}[a-z0-9])$/i.test(part))
  )
    throw 'url'
  return u.href
}
export function bytes(n: string) {
  const b = Number(n)
  return b >= 1048576
    ? (b / 1048576).toFixed(1) + ' MB'
    : b >= 1024
      ? (b / 1024).toFixed(1) + ' KB'
      : b + ' B'
}
