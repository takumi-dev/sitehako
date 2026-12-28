// Verify that the packaged webview mounted and called the native configuration command.
import { spawnSync } from 'node:child_process'
import { resolve } from 'node:path'
import { strict as assert } from 'node:assert'
const path = process.argv[2]
assert(path, 'Expected a path to the desktop executable')
const env = { ...process.env }
if (process.argv.includes('--bundled')) {
  delete env.SITEHAKO_ENGINE
  // Windows still needs its system tools and the installed WebView2 runtime.
  if (process.platform === 'win32') env.PATH = resolve(env.SystemRoot, 'System32')
}
const result = spawnSync(resolve(path), ['--smoke-test'], {
  env, timeout: 60000, stdio: 'inherit', killSignal: 'SIGKILL',
})
if (result.error) throw result.error
assert.equal(result.status, 42, 'Webview startup or engine discovery failed')
console.log('React mounted, native IPC connected and engine detected')
