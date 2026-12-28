import { chromium } from 'playwright-core'
import { readFile } from 'node:fs/promises'
import assert from 'node:assert/strict'
const html = await readFile('dist/standalone.html', 'utf8')
const browser = await chromium.launch({ channel: 'chrome', chromiumSandbox: true, timeout: 20000 })
try {
  for (const width of [390, 1160]) {
    const page = await browser.newPage({ viewport: { width, height: 830 } })
    page.setDefaultTimeout(8000)
    const errors = []
    page.on('pageerror', (e) => errors.push(e.message))
    await page.route('**/*', (route) =>
      route.request().url() === 'https://example.invalid/'
        ? route.fulfill({ contentType: 'text/html', body: html })
        : route.abort(),
    )
    await page.goto('https://example.invalid/')
    const button = (name) => page.getByRole('button', { name, exact: true })
    await button('コマンドを作成').click()
    await page.getByRole('alert').waitFor()
    await page.getByLabel('URL', { exact: true }).fill('https://example.org/')
    await page.getByText('サイト移管', { exact: true }).click()
    await button('詳細設定').click()
    await page.locator('.options select').selectOption('0')
    await page.getByRole('spinbutton').fill('100')
    await page.getByText(/素材はページ数に含まれません/).waitFor()
    await page.getByLabel('外部ドメインの素材も取得する').check()
    await button('コマンドを作成').click()
    const cmd = await page.getByLabel('Command').inputValue()
    assert.match(cmd, /--single-page/)
    assert.doesNotMatch(cmd, /--max-visited-urls=100'|--disable-all-assets/)
    assert.match(cmd, /--allowed-domain-for-external-files=\*/)
    assert.doesNotMatch(cmd, /--disable-images/)
    assert.match(cmd, /--offline-export-preserve-url-structure/)
    assert.match(cmd, /--offline-export-remove-unwanted-code=0/)
    await page.locator('.options select').selectOption('2')
    await button('コマンドを作成').click()
    const multi = await page.getByLabel('Command').inputValue()
    assert.match(multi, /--disable-all-assets.*--max-visited-urls=100'.*--max-depth=2/)
    assert.match(multi, /--url-list=pages.txt.*--single-page/)
    assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth))
    await page.getByLabel('Language').selectOption('en')
    await button('Get command').waitFor()
    assert.deepEqual(errors, [])
    await page.close()
    console.log('Command generation and layout OK:', width)
  }
  const page = await browser.newPage({ viewport: { width: 1160, height: 820 } })
  page.setDefaultTimeout(8000)
  await page.route('**/*', (route) =>
    route.request().url() === 'https://example.invalid/'
      ? route.fulfill({ contentType: 'text/html', body: html })
      : route.abort(),
  )
  await page.addInitScript(() => {
    window.actions = []
    window.starts = []
    const samples = [
      ['running', '0', '0', '0', '0', '2', 'false', 'discover', '3', '0'],
      ['running', '0', '0', '0', '0', '4', 'false', 'fetch', '12', '3'],
      ['running', '0', '0', '0', '0', '17', 'false', 'fetch', '25', '3'],
      ['running', '2', '30', '200', '20', '25', 'false', 'write', '25', '3'],
    ]
    window.advanceSample = () => samples.shift()
    window.__TAURI__ = {
      core: {
        invoke: async (_, { action, args }) => {
          if (action === 'start') window.starts.push(args)
          window.actions.push(action)
          if (action === 'poll' && samples.length) return [...samples[0]]
          return {
            config: ['Downloads/SiteHako', 'true'],
            start: ['test' + window.starts.length],
            poll: ['partial', '3', '96', '8094', '70', '100', 'true'],
            zip: [],
            list: ['test2', 'test1'].flatMap((id) => [
              id, 'example.org', 'offline', '10', 'partial', '3', '96', '8094', String(id === 'test2'),
            ]),
            preview: [],
          }[action]
        },
      },
    }
  })
  await page.goto('https://example.invalid/')
  await page.getByLabel('URL', { exact: true }).fill('https://example.org/')
  const btn = (name) => page.getByRole('button', { name, exact: true })
  await btn('詳細設定').click()
  await page.getByRole('spinbutton').fill('3')
  await page.locator('.options select').selectOption('1')
  await btn('保存を開始').click()
  // Hold each sample until the DOM actually shows it. A slow CI runner
  // can otherwise miss a transient frame between Playwright retries.
  for (const label of ['処理済み 2 / 3 件', '処理済み 4 / 12 件', '処理済み 17 / 25 件', '書き出したファイル 30']) {
    await page.locator('.live p').filter({ hasText: label }).waitFor()
    await page.evaluate(() => window.advanceSample())
  }
  await page.getByRole('heading', { name: '一部を保存しました' }).waitFor()
  assert.equal(await btn('内容を検査').count(), 0)
  await page.getByText('画像 70', { exact: true }).waitFor()
  await page.getByText(/CDN/).waitFor()
  assert(await btn('ZIPを作成').isEnabled())
  const retry = btn('上限を1,000ページに増やして再保存')
  await retry.click()
  await page.getByRole('heading', { name: '一部を保存しました' }).waitFor()
  await retry.waitFor({ state: 'detached' })
  assert.deepEqual(await page.evaluate(() => window.starts), [
    ['https://example.org/', 'offline', '3', '1', '0', '1', '1'],
    ['https://example.org/', 'offline', '1000', '1', '0', '1', '1'],
  ])
  await btn('プレビュー').click()
  await btn('キャンセル').click()
  assert(!(await page.evaluate(() => window.actions)).includes('preview'))
  await btn('プレビュー').click()
  await btn('信頼して開く').click()
  await page.waitForFunction(() => window.actions.includes('preview'))
  await btn('ZIPを作成').click()
  await btn('ZIP作成済み').waitFor()
  assert(await btn('ZIP作成済み').isDisabled())
  assert(await btn('ZIPを作成').isEnabled())
  assert.equal(await btn('内容を検査').count(), 0)
  const actions = await page.evaluate(() => window.actions)
  assert.deepEqual(actions.slice(-2), ['zip', 'list'])
  assert(!actions.includes('audit'))
  console.log('Image settings, retry, preview consent and direct partial ZIP passed')
} finally {
  await browser.close()
}
