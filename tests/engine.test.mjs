import { test } from 'node:test'
import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { createServer } from 'node:http'
import { createInterface } from 'node:readline'
import { once } from 'node:events'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import {
  mkdtemp,
  mkdir,
  rm,
  readFile,
  stat,
  readdir,
  writeFile,
  symlink,
  truncate,
} from 'node:fs/promises'
import { setTimeout as delay } from 'node:timers/promises'

const exe =
  process.env.SITEHAKO_TEST_CORE ||
  resolve('native/target/debug/sitehako-core' + (process.platform === 'win32' ? '.exe' : ''))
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
    stdio: ['pipe', 'pipe', 'inherit'],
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
  for (const action of ['folder', 'zip', 'preview', 'logs', 'reveal-zip'])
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
    const image = await readFile('packaging/windows/Assets/Logo44.png')
    const requests = []
    const server = createServer((req, res) => {
      const url = req.url
      requests.push(url)
      if (url === '/second.png') {
        return setTimeout(() => res.writeHead(200, { 'Content-Type': 'image/png' }).end(image), 700)
      }
      if (url === '/app.js')
        return res.writeHead(200, { 'Content-Type': 'application/javascript' }).end('void 0')
      if (url === '/slow/') return
      if (url === '/robots.txt')
        return res.writeHead(200, { 'Content-Type': 'text/plain' }).end('User-agent: *\nAllow: /\n')
      if (url === '/img/photo.png' || url === '/img/photo.png?')
        return res.writeHead(200, { 'Content-Type': 'image/png' }).end(image)
      if (url === '/test.css')
        return res.writeHead(200, { 'Content-Type': 'text/css' }).end('p{color:teal}')
      if (!['/', '/child/'].includes(url)) return res.writeHead(404).end()
      res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' })
      res.end(
        '<!doctype html><html lang="ja"><head><title>Example</title><link rel="stylesheet" href="/test.css"></head><body><main><h1>' +
          (url === '/' ? '入口ページ' : '子ページ') +
          '</h1><iframe src="https://www.youtube.com/embed/test?start=12&amp;end=25" allowfullscreen></iframe>' +
          '<iframe src="//www.youtube-nocookie.com/embed/test"></iframe>' +
          '<iframe src="https://player.vimeo.com/video/123?h=demo"></iframe>' +
          '<img src="' + (url === '/' ? 'img/photo.png?' : '/img/photo.png?') + '" alt="Photo"><img src="/second.png" alt="Second"><script src="/app.js"></script><p>保存用のテスト記事。内容を確認します。</p><a href="/child/">続きを読む</a></main></body></html>',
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
      const [ok, id] = await ask('start', base + '/', mode, '2', '1', mode === 'offline' ? '1' : '0', '1', '1')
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
      const log = await readFile(join(folder, 'engine.log'), 'utf8').catch(() =>
        readFile(join(folder, 'discovery.log'), 'utf8'))
      const summary = await readFile(join(folder, 'audit.json'), 'utf8').catch(() => 'unavailable')
      if (row[1] !== 'done') {
        const output = join(folder, 'site')
        const names = await readdir(output, { recursive: true })
        console.log('Local fixture output', mode, names)
        for (const file of names.filter(name => name.endsWith('.html'))) {
          const html = await readFile(join(output, file), 'utf8')
          console.log(file, html.match(/(?:href|src)=["'][^"']+["']/gi))
        }
      }
      assert.equal(row[1], 'done', [mode, summary, log.replaceAll(root, '[temp]').slice(-1600)].join('\n'))
      assert.equal(JSON.parse(summary).pages, 2, 'Redirect shortcuts must not count as saved pages')
      const site = join(folder, 'site')
      const files = await readdir(site, { recursive: true })
      console.log(mode, files.slice(0, 15))
      const pages = files.filter((f) => f.endsWith(mode === 'md' ? '.md' : '.html'))
      const all = (await Promise.all(pages.map((f) => readFile(join(site, f), 'utf8')))).join('\n')
      assert.match(all, /入口ページ/)
      assert.match(all, /子ページ/)
      if (mode !== 'md') {
        assert.match(all, /src="https:\/\/www\.youtube\.com\/embed\/test\?start=12&(?:amp;)?end=25"/)
        assert.match(all, /src="https:\/\/www\.youtube-nocookie\.com\/embed\/test"/)
        assert.match(all, /src="https:\/\/player\.vimeo\.com\/video\/123\?h=demo"/)
        assert(!files.some(name => /youtube|vimeo/.test(name)))
        assert(files.some((f) => f.endsWith('.css')))
        assert(Number(row[5]) >= 1, 'An image file should have been saved')
        // Resolve each rewritten src as a browser opening the local HTML would.
        let linked = 0
        for (const name of pages) {
          const path = join(site, name)
          const body = await readFile(path, 'utf8')
          if (!/入口ページ|子ページ/.test(body)) continue
          const src = body.match(/<img\b[^>]*?\bsrc=["']([^"']+)["']/i)?.[1]
          assert(src, name)
          const url = new URL(src, pathToFileURL(path))
          assert.equal(url.protocol, 'file:')
          const local = fileURLToPath(url)
          assert(files.some((file) => join(site, file) === local), src)
          assert.deepEqual(await readFile(local), image, name)
          linked++
        }
        assert.equal(linked, 2)
      }
      if (mode === 'migrate') assert(files.includes(join('child', 'index.html')))
      assert.deepEqual(await ask('zip', id), ['ok'])
      assert.deepEqual(await ask('zip', id), ['error', 'exists'])
      const zip = join(folder, 'site.zip')
      assert((await stat(zip)).size > 0)
      const exported = await extract(folder)
      for (const name of files) {
        const original = join(site, name)
        if ((await stat(original)).isFile()) {
          assert.deepEqual(await readFile(join(folder, 'extracted', name)), await readFile(original))
        }
      }
      assert.doesNotMatch(exported.join('\n'), /engine\.log|info\.txt|report\.json/)
      assert(exported.some((name) => name.endsWith(mode === 'md' ? '.md' : '.html')))
    }
    requests.length = 0
    const [ok, single] = await ask('start', base + '/', 'offline', '1', '10', '0', '1', '1')
    assert.equal(ok, 'ok')
    let singleRow
    let early = false
    const deadline = performance.now() + 60000
    do {
      await delay(100)
      singleRow = await ask('poll')
      if (singleRow[1] !== 'running') break
      if (singleRow[8] === 'fetch' && singleRow[3] === '0' && Number(singleRow[6]) > 0) early = true
    } while (performance.now() < deadline)
    assert(early, 'Expected live progress before files appeared')
    assert(['done', 'partial'].includes(singleRow[1]))
    assert.equal(singleRow[2], '1')
    assert(Number(singleRow[5]) >= 2)
    assert(!requests.includes('/child/'), 'Page limit must prevent fetching the child')
    const saved = await readdir(join(root, single, 'site'), { recursive: true })
    for (const ext of ['.css', '.js', '.png']) assert(saved.some(x => x.endsWith(ext)), ext)
    assert.deepEqual(await ask('zip', single), ['ok'])
    const slow = ['start', base + '/slow/', 'offline', '10', '0', '0', '1', '0']
    assert.equal((await ask(...slow))[0], 'ok')
    assert.deepEqual(await ask(...slow), ['error', 'busy'])
    assert.equal((await ask('stop'))[1], 'cancelled')
    const history = await ask('list')
    assert.equal(history.length, 1 + 5 * 9)
    assert.equal(history.filter((x) => x === 'done').length, singleRow[1] === 'done' ? 4 : 3)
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
      ['offline', 'zero', 'empty'],
      ['md', 'blank', 'empty'],
      ['offline', 'shell', 'empty'],
      ['migrate', 'broken', 'partial'],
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
      if (expected !== 'done') {
        if (expected === 'partial') {
          assert.deepEqual(row.slice(5), ['1', '3', 'true'])
          const folder = join(root, id)
          assert.deepEqual(await ask('zip', id), ['ok'])
          const names = await extract(folder)
          assert(names.includes('zero.css'))
          assert.doesNotMatch(names.join('\n'), /audit\.json|engine\.log|report\.json|info\.txt/)
          assert.match(await readFile(join(folder, 'extracted', 'index.html'), 'utf8'), /lost.png/)
          assert.deepEqual(await readFile(join(folder, 'extracted', 'saved.PNG')), Buffer.from([0, 255, 128]))
          const [ok, state, raw] = await ask('audit', id)
          const audit = JSON.parse(raw)
          assert.deepEqual(
            [ok, state, audit.empty, audit.http, audit.missing],
            ['ok', 'partial', 1, 2, 2],
          )
        } else {
          assert.deepEqual(await ask('zip', id), ['error', 'incomplete'])
        }
        if (expected === 'empty') assert.equal(row[2], '0')
        continue
      }
      assert.deepEqual(row, ['ok', 'done', '2', '3', '17', '0', '1', 'false'])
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
    assert.equal(list.length, 91)
    assert.equal(list.filter((x) => x === 'done').length, 3)
    assert.equal(list.filter((x) => x === 'true').length, 4)

    async function sample(suffix, limit, depth, expected) {
      const [started, id] = await ask('start', 'https://example.org/' + suffix,
        'offline', limit, depth, '1', '1', '1')
      assert.equal(started, 'ok')
      const updates = []
      const deadline = performance.now() + 15000
      while (performance.now() < deadline) {
        const row = await ask('poll')
        if (row[1] !== 'running') {
          assert.equal(row[1], expected)
          return { updates, row, dir: join(root, id) }
        }
        if (suffix === 'live' && Number(row[6]) > 0) {
          const [ok, json] = await ask('logs', id)
          assert.equal(ok, 'ok')
          assert(JSON.parse(json).some(r => r.status === 200 && r.done === Number(row[6])))
        }
        updates.push(row)
        await delay(30)
      }
      assert.fail('Test engine did not finish')
    }
    const { updates, row, dir: live } = await sample('live', '2', '1', 'done')
    assert.deepEqual(row.slice(2, 4), ['2', '7'])
    assert.equal(row[5], '3')
    assert.equal(await readFile(join(live, 'site', 'x.jpg'), 'utf8'), 'image1')
    // Progress arrives while site/ is still empty, before the export is written.
    for (const [phase, done, total] of [
      ['discover', '1', '2'], ['fetch', '1', '5'], ['fetch', '4', '7'],
    ]) {
      assert(updates.some(r => r[8] === phase && r[3] === '0' && r[6] === done && r[9] === total))
    }
    assert(updates.some(r => r[8] === 'write' && r[3] === '6'))
    for (const [limit, depth] of [['1', '10'], ['300', '0']]) {
      const { row, dir } = await sample('one', limit, depth, 'done')
      assert.equal(row[2], '1')
      assert.equal(row[3], '5')
      assert.equal(row[5], '2')
      assert(!(await readdir(dir)).includes('discovery.json'))
    }
    const only = await sample('one', '200', '10', 'done')
    assert.equal(only.row[2], '1')
    assert((await readdir(only.dir)).includes('discovery.json'))
    assert(!(await readdir(only.dir)).includes('pages.txt'))
    await sample('bad-report', '3', '2', 'failed')
    await sample('no-pages', '3', '2', 'empty')
    const [, between] = await ask('start', 'https://example.org/live', 'offline', '2', '1', '0', '1', '1')
    await delay(600)
    assert.equal((await ask('stop'))[1], 'cancelled')
    assert(!(await readdir(join(root, between))).includes('engine.log'))
  },
)

async function exported(root, id = 'sh-10-example.org', mode = 'offline') {
  const dir = join(root, id)
  const site = join(dir, 'site')
  await mkdir(site, { recursive: true })
  await writeFile(join(dir, 'info.txt'), 'example.org\n' + mode + '\n10')
  await writeFile(join(dir, 'result.txt'), 'done')
  await writeFile(join(dir, 'report.json'), JSON.stringify({ results: [{ status: '200' }] }))
  await writeFile(join(site, 'index.html'), '<h1>Docs</h1>')
  return { id, dir, site }
}

test('request logs are bounded, newest first, and omit URL secrets and arbitrary text', async t => {
  const { ask, root } = await setup(t)
  const { id, dir } = await exported(root)
  const log = join(dir, 'engine.log')
  const read = async () => {
    const [ok, json] = await ask('logs', id)
    assert.equal(ok, 'ok')
    assert.doesNotMatch(json, /secret|private|example\.org/)
    return JSON.parse(json)
  }
  assert.deepEqual(await read(), [])
  await writeFile(join(dir, 'discovery.log'), '1/2 | / | 200 | HTML | 25 ms | 2 kB\r\n')
  await writeFile(log, [
    'secret', '0/2 | /secret | 200 | HTML', '1/2 | /secret | 700 | HTML',
    '1/3 | https://secret@example.org/private/file.png?key=secret#private | 404 | Image | 1.2 s | 0 B',
    '2/3 | /private/test%40secret | -2:TIM | Other | 5 s | 0 B',
    '3/3 | /app.js#secret | 302 | secret | secret ms | 3 secret', '4/5 | /secret | 2',
  ].join('\r'))
  const rows = await read()
  assert.deepEqual(rows.map(r => [r.name, r.phase, r.status]), [
    ['app.js', 'fetch', 302], ['…', 'fetch', -2], ['file.png', 'fetch', 404], ['/', 'discover', 200],
  ])
  assert.deepEqual([rows[2].kind, rows[2].time, rows[2].size], ['Image', '1.2 s', '0 B'])
  await writeFile(log, 'x'.repeat(70000) + '\n' + '1/1 | /ok | 200 | HTML | - | -\n'.repeat(350))
  assert.equal((await read()).length, 300)
  await rm(log)
  await mkdir(log)
  assert.deepEqual(await ask('logs', id), ['error', 'io'])
  await rm(log, { recursive: true })
  if (process.platform !== 'win32') {
    await symlink(join(dir, 'info.txt'), log)
    await symlink(join(dir, 'info.txt'), join(dir, 'site.zip'))
    assert.deepEqual(await ask('logs', id), ['error', 'io'])
    assert.deepEqual(await ask('reveal-zip', id), ['error', 'io'])
  }
})

test('ZIP works for legacy saves with missing links and no report, without changing the source', async (t) => {
  const { ask, root } = await setup(t)
  const { site, id, dir } = await exported(root)
  assert.equal((await ask('list'))[5], 'partial')
  await rm(join(dir, 'report.json'))
  const body = '<h1>Site</h1><a href="guide.html">Guide</a>'
  await writeFile(join(site, 'index.html'), body)
  assert.deepEqual(await ask('zip', id), ['ok'])
  await extract(dir)
  assert.equal(await readFile(join(dir, 'extracted', 'index.html'), 'utf8'), body)
  assert.equal(await readFile(join(site, 'index.html'), 'utf8'), body)
  await rm(join(dir, 'site.zip'))
  await writeFile(join(dir, 'report.json'), '{"results":[{"status":"200"}]}')
  await writeFile(join(site, 'guide.html'), '<section>Guide</section>')
  assert.equal((await ask('audit', id))[1], 'done')
  await writeFile(join(dir, '.exporting.zip'), 'keep')
  assert.deepEqual(await ask('zip', id), ['error', 'exists'])
  assert.equal(await readFile(join(dir, '.exporting.zip'), 'utf8'), 'keep')
  await rm(join(dir, '.exporting.zip'))
  await writeFile(join(site, 'index.html'), '  ')
  assert.equal((await ask('audit', id))[1], 'partial')
  await truncate(join(site, 'guide.html'), 0)
  assert.deepEqual(await ask('preview', id), ['error', 'empty'])
  await truncate(join(site, 'index.html'), 0)
  assert.deepEqual(await ask('zip', id), ['error', 'empty'])
  await writeFile(join(dir, 'result.txt'), 'failed')
  await writeFile(join(site, 'index.html'), 'recovered')
  assert.deepEqual(await ask('preview', id), ['error', 'incomplete'])
  assert.deepEqual(await ask('zip', id), ['error', 'incomplete'])
  assert.deepEqual(await ask('unknown'), ['error', 'args'])
})

test('checks relative, escaped, Unicode and nested references without fetching anything', async (t) => {
  const { ask, root } = await setup(t)
  const { site, id, dir } = await exported(root)
  const name = '資料 📚.html'
  await mkdir(join(site, 'nested'))
  await writeFile(join(site, name), '<h1>Detail</h1>')
  await writeFile(
    join(site, 'nested', 'index.html'),
    '<a href="../' + encodeURIComponent(name) + '?lang=en#anchor">OK</a>',
  )
  await writeFile(
    join(site, 'index.html'),
    '<h1>Home</h1><img src="a.png"><a href="nested/index.html">nested</a><a href="#top">top</a><a href="https://example.org/">External</a>',
  )
  await writeFile(join(site, 'a.png'), 'asset')
  const inspect = async () => {
    const [ok, state, data] = await ask('audit', id)
    assert.equal(ok, 'ok')
    return { state, ...JSON.parse(data) }
  }
  assert.equal((await inspect()).state, 'done')
  await rm(join(site, name))
  assert.equal((await inspect()).missing, 1)
  await writeFile(
    join(site, 'nested', 'index.html'),
    '<base href="https://example.com/"><h1>External</h1>',
  )
  assert.equal((await inspect()).unchecked, 1)
  await writeFile(join(site, 'nested', 'index.html'), '<img src="https://example.com/1.png">')
  assert.equal((await inspect()).unchecked, 1)
  await writeFile(join(site, 'nested', 'index.html'), '<h2>OK</h2><a href="/a.png">file</a>')
  assert.equal((await inspect()).missing, 1)
  await writeFile(join(dir, 'info.txt'), 'example.org\nmigrate\n10')
  assert.equal((await inspect()).state, 'done')
  for (const [body, errors, unknown] of [
    ['{', 0, 1],
    ['{}', 0, 1],
    ['{"results":[]}', 0, 1],
    ['{"results":[{"status":0},{"status":"429"},{"status":302},{}]}', 2, 1],
  ]) {
    await writeFile(join(dir, 'report.json'), body)
    const a = await inspect()
    assert.deepEqual([a.state, a.http, a.unchecked], ['partial', errors, unknown])
  }
  await rm(join(dir, 'report.json'))
  assert.equal((await inspect()).unchecked, 1)
  await writeFile(join(site, 'odd.htm'), Buffer.from([255, 254]))
  await writeFile(join(site, 'large.html'), 'large')
  await truncate(join(site, 'large.html'), 4 * 1024 * 1024 + 1)
  assert.equal((await inspect()).unchecked, 3)
})

test('history ignores malformed entries and normalizes interrupted saves', async (t) => {
  const { ask, root } = await setup(t)
  const { dir, id } = await exported(root)
  for (const info of [
    '',
    'a\nmd',
    'host\tbad\nmd\n3',
    'example.org\nraw\n3',
    'example.org\nmd\n-1',
    'x'.repeat(1025),
  ]) {
    await writeFile(join(dir, 'info.txt'), info)
    assert.deepEqual(await ask('list'), ['ok'])
    assert.deepEqual(await ask('audit', id), ['error', 'args'])
  }
  await writeFile(join(dir, 'info.txt'), 'example.org\noffline\n10')
  await writeFile(join(dir, 'result.txt'), 'done\tbad')
  assert.equal((await ask('list'))[5], 'interrupted')
  await rm(join(dir, 'result.txt'))
  assert.equal((await ask('list'))[5], 'interrupted')
  await rm(join(dir, 'site'), { recursive: true })
  assert.deepEqual(await ask('list'), ['ok'])
  assert.deepEqual(await ask('zip', id), ['error', 'io'])
})

test(
  'rejects symbolic links inside a saved site and in job metadata',
  { skip: process.platform === 'win32' },
  async (t) => {
    const { ask, root } = await setup(t)
    const { dir, id, site } = await exported(root)
    await symlink(join(dir, 'info.txt'), join(site, 'alias.html'))
    assert.deepEqual(await ask('list'), ['ok'])
    for (const action of ['audit', 'preview', 'zip'])
      assert.deepEqual(await ask(action, id), ['error', 'io'])
    await rm(join(site, 'alias.html'))
    await rm(join(dir, 'info.txt'))
    await symlink(join(dir, 'report.json'), join(dir, 'info.txt'))
    assert.deepEqual(await ask('folder', id), ['error', 'io'])
  },
)

test('engine launch failures and unavailable destinations leave no successful job', async (t) => {
  const bad = join(await mkdtemp(join(tmpdir(), 'engine-')), 'not-executable')
  t.after(() => rm(resolve(bad, '..'), { recursive: true, force: true }))
  await writeFile(bad, 'invalid')
  const { root, ask } = await setup(t, bad)
  const args = ['start', 'https://example.org/', 'offline', '10', '0', '0', '0', '1']
  assert.deepEqual(await ask(...args), ['error', 'launch'])
  assert.equal((await ask('list'))[5], 'failed')
  await rm(root, { recursive: true })
  assert.deepEqual(await ask('list'), ['ok'])
  await writeFile(root, 'occupied')
  assert.deepEqual(await ask(...args), ['error', 'io'])
  assert.equal(await readFile(root, 'utf8'), 'occupied')
})

test(
  'verify 100, 1,000 and 10,000 linked pages on disk',
  { skip: !process.env.SITEHAKO_STRESS, timeout: 300000 },
  async (t) => {
    const { root, ask } = await setup(t)
    const { site, id } = await exported(root)
    let count = 1
    for (const n of [100, 1000, 10000]) {
      while (count < n) {
        const batch = []
        for (let j = 0; j < 32 && count < n; j++, count++)
          batch.push(
            writeFile(
              join(site, count + '.html'),
              '<a href="' + (count === 1 ? 'index' : count - 1) + '.html">previous</a>',
            ),
          )
        await Promise.all(batch)
      }
      const start = performance.now()
      const [ok, state, raw] = await ask('audit', id)
      const data = JSON.parse(raw)
      assert.deepEqual([ok, state, data.pages, data.missing], ['ok', 'done', n, 0])
      console.log(n, 'HTML files verified in', Math.round(performance.now() - start), 'ms')
    }
  },
)

test('SiteOne shortcut pages require a usable target and never inflate page counts', async (t) => {
  const { root, ask } = await setup(t)
  const { site, id } = await exported(root)
  const stub = (path) => '<!DOCTYPE html><meta http-equiv="refresh" content="0;url=' + path + '">'
  const audit = async () => {
    const [ok, state, data] = await ask('audit', id)
    assert.equal(ok, 'ok')
    const { pages, empty, missing, unchecked } = JSON.parse(data)
    return [state, pages, empty, missing, unchecked]
  }
  const folder = join(site, 'docs', '資料')
  const alias = join(site, 'docs', '資料.html')
  const target = join(folder, 'index.html')
  await mkdir(folder, { recursive: true })
  await writeFile(alias, stub('資料/index.html'))
  assert.deepEqual(await audit(), ['partial', 1, 0, 1, 0])
  assert.deepEqual(await ask('zip', id), ['ok'])
  await writeFile(target, '  ')
  assert.deepEqual(await audit(), ['partial', 1, 1, 0, 0])
  await writeFile(target, '<h1>資料</h1>')
  assert.deepEqual(await audit(), ['done', 2, 0, 0, 0])
  for (const path of ['資料.html', '../index.html', 'https://example.org/', 'missing.html']) {
    await writeFile(alias, stub(path))
    assert.deepEqual(await audit(), ['partial', 2, 1, 0, 1])
  }
  await writeFile(alias, stub('資料/index.html') + '<script>void 0</script>')
  assert.deepEqual(await audit(), ['partial', 2, 1, 0, 1])
  await writeFile(alias, stub('資料/index.html'))
  await rm(join(site, 'index.html'))
  await truncate(target)
  assert.deepEqual(await audit(), ['empty', 0, 1, 0, 0])
})

test('directory aliases cannot pull files from outside a save into a ZIP', async (t) => {
  const { root, ask } = await setup(t)
  const { site, id, dir } = await exported(root)
  const outside = join(root, 'other')
  await mkdir(outside)
  await writeFile(join(outside, 'private.txt'), 'other export')
  await symlink(outside, join(site, 'linked'), process.platform === 'win32' ? 'junction' : 'dir')
  for (const action of ['audit', 'zip', 'preview'])
    assert.deepEqual(await ask(action, id), ['error', 'io'])
  assert.equal((await readdir(dir)).includes('site.zip'), false)
  assert.equal(await readFile(join(outside, 'private.txt'), 'utf8'), 'other export')
})

test('ZIP round trip preserves a binary asset and deeply nested portable filenames', async (t) => {
  const { root, ask } = await setup(t)
  const { site, id, dir } = await exported(root)
  const nested = join('日本語', 'part 2', 'a+b', 'files')
  await mkdir(join(site, nested), { recursive: true })
  const file = join(nested, "data [1] & 'sample'.bin")
  const bytes = Buffer.alloc(1024 * 1024 + 1)
  for (let i = 0; i < bytes.length; i++) bytes[i] = i % 256
  await writeFile(join(site, file), bytes)
  assert.deepEqual(await ask('zip', id), ['ok'])
  const entries = await extract(dir)
  assert(entries.includes(file))
  assert.deepEqual(await readFile(join(dir, 'extracted', file)), bytes)
  assert.equal((await readdir(dir)).includes('.exporting.zip'), false)
})

test('history marks changed files, lost pages and inconsistent audit metadata for review', async (t) => {
  const { root, ask } = await setup(t)
  const { site, dir } = await exported(root)
  const check = async () => (await ask('list')).slice(5, 8)
  const saved = { pages: 1, files: 1, bytes: 13 }
  const record = (values) => writeFile(join(dir, 'audit.json'), JSON.stringify(values))
  await record(saved)
  assert.deepEqual(await check(), ['done', '1', '1'])
  for (const pages of [0, -1, 2, null, '1', undefined]) {
    await record({ ...saved, pages })
    assert.deepEqual(await check(), ['partial', '1', '1'])
  }
  await record(saved)
  await writeFile(join(site, 'style.css'), 'body{}')
  assert.deepEqual(await check(), ['partial', '1', '2'])
  await rm(join(site, 'style.css'))
  await writeFile(join(site, 'index.html'), '<h1>Changed</h1>')
  assert.deepEqual(await check(), ['partial', '1', '1'])
  await rm(join(site, 'index.html'))
  assert.deepEqual(await check(), ['empty', '0', '0'])
})

test('the CLI rejects invalid output paths without breaking message boundaries', (t) => {
  const result = spawnSync(exe, [], {
    env: { ...process.env, SITEHAKO_DIR: 'bad\tpath', SITEHAKO_ENGINE: exe },
    input: 'config\nstart\thttps://example.org/\toffline\t1\t1\t0\t1\t0\npoll\n',
    encoding: 'utf8',
  })
  assert.equal(result.status, 0)
  assert.deepEqual(result.stdout.trim().split(/\r?\n/), ['error\tio', 'error\tio', 'error\tidle'])
})

test('audit enforces byte limits and does not disclose unrelated request data', async (t) => {
  const { root, ask } = await setup(t)
  const { dir, site, id } = await exported(root, 'sh-10-example.org', 'md')
  const file = join(site, 'guide.md')
  const report = join(dir, 'report.json')
  const check = async () => {
    const [ok, state, raw] = await ask('audit', id)
    assert.equal(ok, 'ok')
    assert.doesNotMatch(raw, /private-query|external\.invalid/)
    return { state, ...JSON.parse(raw) }
  }
  await writeFile(file, 'a'.repeat(4 * 1024 * 1024))
  await writeFile(report, JSON.stringify({results:[{url:'https://external.invalid/?private-query',status:'200'}]}))
  assert.equal((await check()).state, 'done')
  await truncate(file, 4 * 1024 * 1024 + 1)
  const large = await check()
  assert.equal(large.unchecked, 1)
  assert.equal(large.state, 'empty')
  await writeFile(file, '# Content')
  await truncate(report, 32 * 1024 * 1024 + 1)
  assert.equal((await check()).state, 'partial')
  await writeFile(report, '{"results":[{"status":"204"}]}')
  for (let i = 0; i < 18; i++) await writeFile(join(site, 'blank' + i + '.md'), '\ufeff\n ')
  const summary = await check()
  assert.equal(summary.empty, 18)
  assert.equal(summary.examples.length, 12)
  assert.equal(new Set(summary.examples).size, 12)
  assert.equal(summary.state, 'partial')
})

test('ambiguous shortcut filenames cannot hide external redirects', async (t) => {
  const { root, ask } = await setup(t)
  const { site, id } = await exported(root)
  const redirect = '<!DOCTYPE html><meta http-equiv="refresh" content="0;url=guide#old/index.html">'
  await writeFile(join(site, 'guide#old.html'), redirect)
  const [ok, state, details] = await ask('audit', id)
  assert.deepEqual([ok, state], ['ok', 'partial'])
  assert.equal(JSON.parse(details).unchecked, 1)
})

test('manual QA site is self-contained with isolated failure and cancellation routes', async () => {
  const { response } = await import('../scripts/qa-site.mjs')
  for (const path of ['/', '/child/']) {
    const [status, type, html] = response(path)
    assert.equal(status, 200)
    assert.match(type, /text\/html; charset=utf-8/)
    for (const [, target] of html.matchAll(/(?:href|src)="([^"]+)"/g)) {
      assert.match(target, /^\/(?!\/)/)
      assert.equal(response(target)[0], 200, target)
    }
  }
  assert.match(response('/')[2], /入口ページ/)
  assert.match(response('/child/')[2], /日本語のテスト記事/)
  assert.match(response('/dot.svg')[2], /orange/)
  assert.match(response('/test.css')[2], /teal/)
  assert.match(response('/broken/')[2], /missing\.html/)
  assert.equal(response('/missing.html')[0], 404)
  assert.equal(response('/slow/')[0], 200)
  assert.equal(response('/robots.txt')[0], 200)
  assert.equal(response('/../LICENSE')[0], 404)
})
