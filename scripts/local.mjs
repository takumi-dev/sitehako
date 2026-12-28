// Development only. Serve the built app on loopback with a per-session capability.
import { createServer } from 'node:http'
import { spawn } from 'node:child_process'
import { randomBytes } from 'node:crypto'
import { createInterface } from 'node:readline'
import { readFile } from 'node:fs/promises'
import { resolve } from 'node:path'
const child = spawn(
  resolve('native/target/debug/sitehako-core' + (process.platform === 'win32' ? '.exe' : '')),
  [],
  { stdio: ['pipe', 'pipe', 'inherit'] },
)
const pending = []
const token = randomBytes(32).toString('hex')
let origin = ''
const lines = createInterface({ input: child.stdout })
lines.on('line', (line) => {
  const [code, ...v] = line.split('\t')
  pending.shift()?.end(JSON.stringify(code === 'ok' ? { value: v } : { error: v[0] }))
})
child.on('exit', () => {
  for (const r of pending) r.end('{"error":"io"}')
  server.close()
})
const server = createServer(async (req, res) => {
  res.setHeader(
    'Content-Security-Policy',
    "default-src 'self'; frame-ancestors 'none'; object-src 'none'; base-uri 'none'",
  )
  res.setHeader('Cache-Control', 'no-store')
  res.setHeader('X-Content-Type-Options', 'nosniff')
  const fail = () => res.writeHead(403).end()
  if ('http://' + req.headers.host !== origin) return fail()
  if (req.method === 'POST' && req.url === '/request') {
    if (req.headers.origin !== origin || req.headers['x-session'] !== token || pending.length >= 8)
      return fail()
    try {
      let raw = ''
      req.setEncoding('utf8')
      for await (const part of req) {
        raw += part
        if (raw.length > 5000) return fail()
      }
      const { action, args } = JSON.parse(raw)
      if (
        !Array.isArray(args) ||
        ![action, ...args].every((x) => typeof x === 'string' && !/[\x00-\x1f]/.test(x))
      )
        return fail()
      res.setHeader('Content-Type', 'application/json')
      pending.push(res)
      child.stdin.write([action, ...args].join('\t') + '\n')
    } catch {
      return fail()
    }
    return
  }
  const path = req.url === '/' ? '/index.html' : req.url
  if (
    req.method !== 'GET' ||
    !/^\/(index\.html|mark\.svg|assets\/[\w.-]+\.(css|js|svg))$/.test(path)
  )
    return fail()
  try {
    const mime = { html: 'text/html', css: 'text/css', js: 'text/javascript', svg: 'image/svg+xml' }
    const data = await readFile('dist' + path)
    res.setHeader('Content-Type', mime[path.split('.').pop()] + '; charset=utf-8')
    res.end(data)
  } catch {
    res.writeHead(404).end()
  }
})
server.listen(0, '127.0.0.1', () => {
  origin = 'http://127.0.0.1:' + server.address().port
  console.log(origin + '/#' + token)
})
for (const sig of ['SIGTERM', 'SIGINT'])
  process.on(sig, () => {
    child.stdin.end()
    server.close()
  })
