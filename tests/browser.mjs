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
    await button('コマンドを作成').click()
    const cmd = await page.getByLabel('Command').inputValue()
    assert.match(cmd, /--single-page/)
    assert.match(cmd, /--offline-export-preserve-url-structure/)
    assert.match(cmd, /--offline-export-remove-unwanted-code=0/)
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
    window.__TAURI__ = {
      core: {
        invoke: async (_, { action }) => {
          window.actions.push(action)
          return {
            config: ['Downloads/SiteHako', 'true'],
            start: ['test'],
            poll: ['partial', '1', '2', '24'],
            audit: [
              'partial',
              JSON.stringify({
                missing: 1,
                empty: 0,
                unchecked: 0,
                http: 1,
                examples: ['index.html'],
              }),
            ],
            preview: [],
          }[action]
        },
      },
    }
  })
  await page.goto('https://example.invalid/')
  await page.getByLabel('URL', { exact: true }).fill('https://example.org/')
  const btn = (name) => page.getByRole('button', { name, exact: true })
  await btn('保存を開始').click()
  await page.getByRole('heading', { name: '要確認' }).waitFor()
  await btn('内容を検査').click()
  await page.getByText(/参照先の問題 1/).waitFor()
  await btn('プレビュー').click()
  await btn('キャンセル').click()
  assert(!(await page.evaluate(() => window.actions)).includes('preview'))
  await btn('プレビュー').click()
  await btn('信頼して開く').click()
  await page.waitForFunction(() => window.actions.includes('preview'))
  console.log('Review and preview confirmation passed')
} finally {
  await browser.close()
}
