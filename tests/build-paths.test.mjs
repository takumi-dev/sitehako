import test from 'node:test'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdtemp, rm, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { tmpdir } from 'node:os'

test('binary path gate detects both encodings without printing the private path', async (t) => {
  const dir = await mkdtemp(join(tmpdir(), 'build check '))
  t.after(() => rm(dir, { recursive: true, force: true }))
  const file = join(dir, 'fixture.bin')
  const run = () =>
    spawnSync(process.execPath, ['scripts/check-build-paths.mjs', file], {
      env: { ...process.env, CARGO_HOME: dir },
      encoding: 'utf8',
    })
  for (const encoding of ['utf8', 'utf16le']) {
    await writeFile(file, Buffer.concat([Buffer.from([0, 255, 1]), Buffer.from(dir, encoding)]))
    const result = run()
    assert.equal(result.status, 1)
    assert.match(result.stderr, /Local build path found/)
    assert.equal((result.stdout + result.stderr).includes(dir), false)
    assert.equal(result.stderr.includes(process.cwd()), false)
  }
  await writeFile(file, '/sitehako/native/src/lib.rs\0/cargo/registry')
  assert.equal(run().status, 0)
})

test('only the upstream hosted registry is recognized, never a second path', async () => {
  const { containsBuildPath } = await import('../scripts/build-path-policy.mjs')
  for (const home of ['/Users/runner', 'C:\\Users\\runneradmin', 'C:/Users/runneradmin']) {
    const sep = home.includes('\\') ? '\\' : '/'
    const cargo = home + sep + '.cargo'
    const file = [cargo, 'registry', 'src', 'crate', 'foo.rs'].join(sep)
    for (const enc of ['utf8', 'utf16le']) {
      const data = Buffer.from(file + '\0' + file, enc)
      assert(containsBuildPath(data, home, false))
      assert(!containsBuildPath(data, home, true))
      assert(!containsBuildPath(data, cargo, true))
      for (const suffix of ['/work/sitehako', '/.cargo/git', '/.cargo/registry/srcx/', '-other']) {
        const mixed = Buffer.concat([data, Buffer.from(home + suffix, enc)])
        assert(containsBuildPath(mixed, home, true))
      }
    }
  }
  const home = '/home/example'
  assert(containsBuildPath(Buffer.from(home + '/.cargo/registry/src/'), home, true))
})
