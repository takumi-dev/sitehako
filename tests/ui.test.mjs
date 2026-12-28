import { test } from 'node:test'
import assert from 'node:assert/strict'
globalThis.window = {}
globalThis.location = { origin: 'https://example.org', hash: '' }
const { normalized, bytes, call, demo, createBridge } = await import('../ui/api.ts')
test('URL validation rejects hidden controls, port zero, credentials and oversized encoded URLs', () => {
  for (const url of [
    '',
    'javascript:alert(1)',
    'file:///a',
    'https://a/?secret=1',
    'http://user@example.org',
    'https://user:password@example.org',
    'https://example.org#top',
    'https://example.org:0',
    'https://example.org:65536',
    'https://a/\0b',
    'https://a/\\b',
    'https://a/中'.padEnd(600, 'あ'),
    'https://a..org',
    'http://-x.com',
    'http://a-.org',
    'https://' + 'x'.repeat(64) + '.org',
  ])
    assert.throws(
      () => normalized(url),
      (x) => x === 'url',
    )
  assert.equal(
    normalized(' HTTPS://EXAMPLE.ORG:443/資料 '),
    'https://example.org/%E8%B3%87%E6%96%99',
  )
  assert.equal(normalized('http://127.0.0.1:8080/'), 'http://127.0.0.1:8080/')
  assert.equal(normalized('https://例え.テスト/'), 'https://xn--r8jz45g.xn--zckzah/')
})
test('size labels change units at the exact boundary', () => {
  for (const [n, label] of [
    [0, '0 B'],
    [1023, '1023 B'],
    [1024, '1.0 KB'],
    [1048576, '1.0 MB'],
  ])
    assert.equal(bytes(String(n)), label)
})
test('standalone demo cannot invoke a crawler', async () => {
  assert.equal(demo, true)
  assert.deepEqual(await call('list'), [])
  await assert.rejects(call('start', 'https://example.org'), (x) => x === 'bridge')
})
test('both native bridges preserve argument order and errors', async () => {
  const webkit = {
    messageHandlers: {
      sitehako: {
        postMessage: async ([action, ...args]) =>
          action === 'list' ? ['ok', ...args] : action === 'bad' ? [] : ['error', 'incomplete'],
      },
    },
  }
  const mac = createBridge({ webkit }, location)
  assert.equal(mac.demo, false)
  assert.deepEqual(await mac.call('list', '日本語'), ['日本語'])
  await assert.rejects(mac.call('zip', 'x'), (x) => x === 'incomplete')
  await assert.rejects(mac.call('bad'), (x) => x === 'bridge')
  const tauri = createBridge({
    webkit,
    __TAURI__: { core: { invoke: async (cmd, data) => [cmd, data.action, ...data.args] } },
  }, location)
  assert.deepEqual(await tauri.call('audit', 'id'), ['request', 'audit', 'id'])
})

test('hosted and standalone demos never send URL fragments to a server', async () => {
  const hash = '#' + 'a'.repeat(64)
  for (const source of [
    { origin: 'https://example.org', hash },
    { origin: 'null', hash: '#docs' },
    { origin: 'http://127.0.0.1:1234', hash: '#docs' },
    { origin: 'http://127.0.0.1:1234', hash: hash + '1' },
    { origin: 'http://127.0.0.1.example.org:1234', hash },
  ]) {
    const bridge = createBridge({ fetch: () => assert.fail('unexpected request') }, source)
    assert.equal(bridge.demo, true)
    assert.deepEqual(await bridge.call('config'), ['Downloads/SiteHako', 'true'])
    await assert.rejects(bridge.call('start'), (e) => e === 'bridge')
  }
})

test('development requests preserve arguments and reject incomplete replies', async () => {
  const token = 'ab'.repeat(32)
  const source = { origin: 'http://127.0.0.1:1234', hash: '#' + token }
  let response
  const bridge = createBridge({
    fetch: async (path, init) => {
      assert.equal(path, '/request')
      assert.equal(init.method, 'POST')
      assert.equal(init.headers['x-session'], token)
      assert.equal(init.redirect, 'error')
      assert.deepEqual(JSON.parse(init.body), { action: 'audit', args: ['id'] })
      return response
    },
  }, source)
  assert.equal(bridge.demo, false)
  response = Response.json({ value: ['done', '{}'] })
  assert.deepEqual(await bridge.call('audit', 'id'), ['done', '{}'])
  response = Response.json({ error: 'incomplete' })
  await assert.rejects(bridge.call('audit', 'id'), (e) => e === 'incomplete')
  for (response of [new Response('', { status: 403 }), Response.json(null), Response.json({}), Response.json({ value: [1] })])
    await assert.rejects(bridge.call('audit', 'id'), (e) => e === 'bridge')
})
