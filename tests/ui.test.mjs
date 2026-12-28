import { test } from 'node:test'
import assert from 'node:assert/strict'
globalThis.window = {}
globalThis.location = { hash: '' }
const { normalized, bytes, call, demo } = await import('../ui/api.ts')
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
  window.__TAURI__ = { core: { invoke: async (cmd, data) => [cmd, data.action, ...data.args] } }
  assert.deepEqual(await call('audit', 'id'), ['request', 'audit', 'id'])
  delete window.__TAURI__
  window.webkit = {
    messageHandlers: {
      sitehako: {
        postMessage: async ([action, ...args]) =>
          action === 'list' ? ['ok', ...args] : ['error', 'incomplete'],
      },
    },
  }
  const mac = await import('../ui/api.ts?mac')
  assert.equal(mac.demo, false)
  assert.deepEqual(await mac.call('list', '日本語'), ['日本語'])
  await assert.rejects(mac.call('zip', 'x'), (x) => x === 'incomplete')
})
