// Remap Rust file!() and panic locations before packaging. Encoded arguments
// preserve spaces in developer home directories and checkout paths.
import { execFileSync } from 'node:child_process'
import { realpathSync } from 'node:fs'
import { homedir } from 'node:os'
import { join, resolve } from 'node:path'
const tauri = process.argv.includes('--tauri')
const home = homedir()
const cargo = resolve(process.env.CARGO_HOME || join(home, '.cargo'))
const flags = process.env.CARGO_ENCODED_RUSTFLAGS
  ? process.env.CARGO_ENCODED_RUSTFLAGS.split('\x1f')
  : (process.env.RUSTFLAGS || '').split(/\s+/).filter(Boolean)
for (const [path, dest] of [
  [home, '/home/builder'],
  [cargo, '/cargo'],
  [process.cwd(), '/sitehako'],
  [realpathSync(process.cwd()), '/sitehako'],
]) {
  flags.push('--remap-path-prefix=' + path + '=' + dest)
}
const dir = tauri ? 'src-tauri' : 'native'
const binary = (tauri ? 'sitehako' : 'sitehako-core') + (process.platform === 'win32' ? '.exe' : '')
execFileSync(
  'cargo',
  [
    'build', '--manifest-path', dir + '/Cargo.toml', '--release', '--locked',
    ...(tauri ? ['--features', 'tauri/custom-protocol'] : []),
  ],
  { stdio: 'inherit', env: { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join('\x1f') } },
)
execFileSync(process.execPath, ['scripts/check-build-paths.mjs', join(dir, 'target', 'release', binary)], {
  stdio: 'inherit',
})
