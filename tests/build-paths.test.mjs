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
