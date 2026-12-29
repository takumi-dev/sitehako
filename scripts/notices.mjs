// Include license files from the exact crates Cargo resolved for the target.
// Do not inject local paths or author details from Cargo's account metadata.
import { execFileSync } from 'node:child_process'
import { dirname, join, resolve } from 'node:path'
import { readFile, readdir, mkdir, writeFile } from 'node:fs/promises'

const [manifest, target, folder, mode] = process.argv.slice(2)
if (!manifest || !target || !folder) throw Error('Expected manifest, target and output directory')
const { packages } = JSON.parse(
  execFileSync(
    'cargo',
    [
      'metadata',
      '--format-version',
      '1',
      '--locked',
      '--offline',
      '--manifest-path',
      manifest,
      '--filter-platform',
      target,
    ],
    { encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 },
  ),
)
const index = [
  'Rust dependency notices',
  'Includes build dependencies. Source links point to the exact upstream crate versions.',
]
const missing = []
for (const p of packages.filter((p) => p.source).sort((a, b) => a.id.localeCompare(b.id))) {
  const root = dirname(p.manifest_path)
  const files = (await readdir(root, { withFileTypes: true }))
    .filter((e) => e.isFile() && /^(licen[sc]e|copying|notice|copyright)([-_.]|$)/i.test(e.name))
    .map((e) => e.name)
    .sort()
  // Some workspace members publish without the repository's root license.
  const fallback =
    p.name.startsWith('objc2') || p.name === 'dispatch2' || p.name === 'block2'
      ? 'objc2-LICENSE.txt'
      : {
          selectors: 'selectors-MPL-2.0.txt',
          'alloc-stdlib': 'alloc-stdlib-BSD.txt',
          'webview2-com': 'WebView2-rs-MIT.txt',
          'webview2-com-macros': 'WebView2-rs-MIT.txt',
          'webview2-com-sys': 'WebView2-rs-MIT.txt',
        }[p.name]
  if (!files.length && !fallback) missing.push(p.name)
  index.push(
    '',
    p.name + ' ' + p.version + ' — ' + (p.license || 'see license file'),
    'https://crates.io/crates/' + p.name + '/' + p.version,
  )
  if (!files.length && fallback)
    index.push(fallback, await readFile(join('notices', fallback), 'utf8'))
  for (const file of files) index.push(file, await readFile(join(root, file), 'utf8'))
}
const output = resolve(folder, 'rust-licenses.txt')
const expected = index.join('\n')
if (mode === '--verify') {
  if ((await readFile(output, 'utf8')) !== expected)
    throw Error('Rust notices are out of date for ' + target)
} else {
  if (mode !== undefined) throw Error('Unknown mode')
  await mkdir(folder, { recursive: true })
  await writeFile(output, expected)
}
console.log(
  packages.length,
  'Rust packages inspected. Review any missing license texts:',
  missing.join(', ') || 'none',
)

if (missing.length) process.exitCode = 1
