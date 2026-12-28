// Standalone fixture for desktop acceptance checks. No disk access, external
// requests or writes. Run on the same machine as the app with Node.js 24+.
import { createServer } from 'node:http'
import { pathToFileURL } from 'node:url'

const page = (title, body) => `<!doctype html><html lang="ja"><head>
<meta charset="utf-8"><title>${title} | SiteHako QA</title>
<link rel="stylesheet" href="/test.css"></head>
<body><main><h1>${title}</h1>${body}</main></body></html>`
const pages = new Map([
  ['/', page('入口ページ', '<p>保存内容を確認します。</p><img alt="丸印" src="/dot.svg"><a href="/child/">子ページへ</a>')],
  ['/child/', page('子ページ', '<p>日本語のテスト記事です。</p><a href="/">入口へ戻る</a>')],
  ['/broken/', page('参照先の不足', '<a href="/missing.html">存在しない記事</a>')],
  ['/slow/', page('停止の確認', '<p>応答を遅らせたページです。</p>')],
])

export function response(path) {
  if (path === '/robots.txt') return [200, 'text/plain', 'User-agent: *\nAllow: /\n']
  if (path === '/test.css') return [200, 'text/css', 'h1 {color: teal} img {display:block}']
  if (path === '/dot.svg')
    return [200, 'image/svg+xml', '<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48"><circle cx="24" cy="24" r="20" fill="orange"/></svg>']
  if (pages.has(path)) return [200, 'text/html; charset=utf-8', pages.get(path)]
  return [404, 'text/plain', 'Not found']
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const server = createServer((req, res) => {
    const [status, type, body] = response(req.url)
    const send = () => res.writeHead(status, { 'Content-Type': type, 'Cache-Control': 'no-store' }).end(body)
    if (req.url !== '/slow/') return send()
    const pending = setTimeout(send, 15000)
    res.on('close', () => clearTimeout(pending))
  })
  server.listen(0, '127.0.0.1', () => {
    const root = 'http://127.0.0.1:' + server.address().port
    console.log('Save:', root + '/', '\nMissing link:', root + '/broken/', '\nCancel:', root + '/slow/')
    console.log('Stop with Ctrl+C. Auto-stop after 30 minutes.')
    setTimeout(() => {
      server.close()
      server.closeAllConnections()
    }, 30 * 60 * 1000).unref()
  })
}
