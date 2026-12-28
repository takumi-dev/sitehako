import { test } from 'node:test'
import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { createServer } from 'node:http'
import { createInterface } from 'node:readline'
import { once } from 'node:events'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { mkdtemp, mkdir, rm, readFile, stat, readdir } from 'node:fs/promises'
import { setTimeout as delay } from 'node:timers/promises'

const exe = resolve(
  'native/target/debug/sitehako-core' + (process.platform === 'win32' ? '.exe' : ''),
)
async function extract(folder) {
  await mkdir(join(folder, 'extracted'))
  const [command, args] =
    process.platform === 'win32'
      ? [
          'pwsh.exe',
          [
            '-NoProfile',
            '-NonInteractive',
            '-Command',
            "$ErrorActionPreference='Stop'; Expand-Archive -LiteralPath site.zip -DestinationPath extracted",
          ],
        ]
      : ['unzip', ['-q', 'site.zip', '-d', 'extracted']]
  const result = spawnSync(command, args, { cwd: folder, encoding: 'utf8' })
  assert.equal(result.status, 0, result.stderr)
  return readdir(join(folder, 'extracted'), { recursive: true })
}

async function setup(t, engine) {
  const root = await mkdtemp(join(tmpdir(), 'sitehako test 日本語 '))
  const child = spawn(exe, [], {
    env: { ...process.env, SITEHAKO_DIR: root, ...(engine ? { SITEHAKO_ENGINE: engine } : {}) },
  })
  const lines = createInterface({ input: child.stdout })
  t.after(async () => {
    child.stdin.end()
    if (child.exitCode === null) await once(child, 'exit')
    await rm(root, { recursive: true, force: true })
  })
  const ask = async (...args) => {
    const line = once(lines, 'line')
    child.stdin.write(args.join('\t') + '\n')
    return (await line)[0].split('\t')
  }
  return { root, ask }
}

test('invalid requests cannot start a job or select a file', async (t) => {
  const { ask, root } = await setup(t)
  for (const url of [
    'file:///a',
    'http://user:pass@example.org',
    'https://example.org/?token=x',
    '--upload',
    'http://x:99999',
    'https://bad host/',
  ]) {
    assert.deepEqual(await ask('start', url, 'offline', '100', '2', '0', '1', '1'), [
      'error',
      'url',
    ])
  }
  for (const action of ['folder', 'zip', 'preview'])
    assert.deepEqual(await ask(action, '../../outside'), ['error', 'args'])
  assert.deepEqual(await ask('stop'), ['error', 'idle'])
  assert.deepEqual(await readdir(root), [])
})

test(
  'SiteOne CLI round trip, separate history, ZIP, interruption',
  { timeout: 300000 },
  async (t) => {
    const { ask, root } = await setup(t)
    const config = await ask('config')
    if (config[2] !== 'true') {
      if (process.env.REQUIRE_ENGINE) assert.fail('SiteOne Crawler missing')
      return t.skip('requires SiteOne Crawler')
    }
    const server = createServer((req, res) => {
      const url = req.url
      if (url === '/slow/') return
      if (url === '/robots.txt')
        return res.writeHead(200, { 'Content-Type': 'text/plain' }).end('User-agent: *\nAllow: /\n')
      if (url === '/test.css')
        return res.writeHead(200, { 'Content-Type': 'text/css' }).end('p{color:teal}')
      if (!['/', '/child/'].includes(url)) return res.writeHead(404).end()
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' })
      res.end(
        '<!doctype html><html lang="ja"><head><title>Example</title><link rel="stylesheet" href="/test.css"></head><body><main><h1>' +
          (url === '/' ? '入口ページ' : '子ページ') +
          '</h1><p>保存用のテスト記事。内容を確認します。</p><a href="/child/">続きを読む</a></main></body></html>',
      )
    })
    server.listen(0, '127.0.0.1')
    await once(server, 'listening')
    t.after(() => {
      server.closeAllConnections()
      server.close()
    })
    const base = 'http://127.0.0.1:' + server.address().port
    for (const mode of ['offline', 'migrate', 'md']) {
      const [ok, id] = await ask('start', base + '/', mode, '100', '10', '0', '1', '1')
      assert.equal(ok, 'ok', id)
      let row
      // Hosted runners may stall on the first native launch. Use a real
      // deadline, independent of how often the output directory is scanned.
      const deadline = performance.now() + 90000
      do {
        await delay(200)
        row = await ask('poll')
        if (row[1] !== 'running') break
      } while (performance.now() < deadline)
      const folder = join(root, id)
      const log = await readFile(join(folder, 'engine.log'), 'utf8')
      assert.equal(row[1], 'done', log.replaceAll(root, '[temp]').slice(-1600))
      const site = join(folder, 'site')
      const files = await readdir(site, { recursive: true })
      console.log(mode, files.slice(0, 15))
      const pages = files.filter((f) => f.endsWith(mode === 'md' ? '.md' : '.html'))
      const all = (await Promise.all(pages.map((f) => readFile(join(site, f), 'utf8')))).join('\n')
      assert.match(all, /入口ページ/)
      assert.match(all, /子ページ/)
      if (mode !== 'md') assert(files.some((f) => f.endsWith('.css')))
      if (mode === 'migrate') assert(files.includes(join('child', 'index.html')))
      assert.deepEqual(await ask('zip', id), ['ok'])
      assert.deepEqual(await ask('zip', id), ['error', 'exists'])
      const zip = join(folder, 'site.zip')
      assert((await stat(zip)).size > 0)
      const exported = await extract(folder)
      assert.doesNotMatch(exported.join('\n'), /engine\.log|info\.txt|report\.json/)
      assert(exported.some((name) => name.endsWith(mode === 'md' ? '.md' : '.html')))
    }
    const slow = ['start', base + '/slow/', 'offline', '10', '0', '0', '1', '0']
    assert.equal((await ask(...slow))[0], 'ok')
    assert.deepEqual(await ask(...slow), ['error', 'busy'])
    assert.equal((await ask('stop'))[1], 'cancelled')
    const history = await ask('list')
    assert.equal(history.length, 1 + 4 * 9)
    assert.equal(history.filter((x) => x === 'done').length, 3)
  },
)

test(
  'offline process fixture covers success, cancellation, failures and ZIP',
  { timeout: 90000 },
  async (t) => {
    const engine = resolve(
      'native/target/test-fixture' + (process.platform === 'win32' ? '.exe' : ''),
    )
    const build = spawnSync('rustc', ['--edition=2021', 'tests/fixture.rs', '-o', engine], {
      encoding: 'utf8',
    })
    assert.equal(build.status, 0, build.stderr)
    const { ask, root } = await setup(t, engine)
    for (const [mode, suffix, expected] of [
      ['offline', 'ok', 'done'],
      ['migrate', 'ok', 'done'],
      ['md', 'ok', 'done'],
      ['offline', 'empty', 'empty'],
      ['md', 'fail', 'failed'],
      ['offline', 'slow', 'cancelled'],
    ]) {
      const [ok, id] = await ask(
        'start',
        'https://example.org/' + suffix,
        mode,
        '500',
        '10',
        '0',
        '1',
        '1',
      )
      assert.equal(ok, 'ok', id)
      let row
      if (suffix === 'slow') {
        assert.deepEqual(await ask('start'), ['error', 'busy'])
        row = await ask('stop')
      } else {
        for (let i = 0; i < 100; i++) {
          row = await ask('poll')
          if (row[1] !== 'running') break
          await delay(20)
        }
      }
      assert.equal(row[1], expected)
      assert.deepEqual(await ask('poll'), ['error', 'idle'])
      if (expected !== 'done') continue
      assert.deepEqual(row, ['ok', 'done', '2', '3', '17'])
      assert.deepEqual(await ask('zip', id), ['ok'])
      assert.deepEqual(await ask('zip', id), ['error', 'exists'])
      const folder = join(root, id)
      const entries = await extract(folder)
      const ext = mode === 'md' ? 'md' : 'html'
      if (process.platform === 'win32') {
        // Check the central directory independently of the Windows extractor.
        const archive = await readFile(join(folder, 'site.zip'))
        const name = Buffer.from('記事/1.' + ext)
        const offset = archive.lastIndexOf(name)
        assert(offset >= 46, 'Japanese filename must be encoded as UTF-8 with a portable separator')
        const header = offset - 46
        assert.equal(archive.readUInt32LE(header), 0x02014b50)
        assert.equal(archive.readUInt16LE(header + 28), name.length)
        assert(archive.readUInt16LE(header + 8) & 0x0800, 'ZIP UTF-8 flag must be set')
      }
      assert(entries.includes('index.' + ext))
      assert.doesNotMatch(entries.join('\n'), /engine\.log|report\.json|config\.txt|info\.txt/)
      assert.equal(await readFile(join(folder, 'extracted', '記事', '1.' + ext), 'utf8'), 'fixture')
    }
    const list = await ask('list')
    assert.equal(list.length, 55)
    assert.equal(list.filter((x) => x === 'done').length, 3)
    assert.equal(list.filter((x) => x === 'true').length, 3)
  },
)
