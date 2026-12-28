// Reject local build paths without echoing them into the build log.
import { readFile, realpath } from 'node:fs/promises'
import { homedir } from 'node:os'
import { resolve } from 'node:path'
const files = process.argv.slice(2)
if (!files.length) throw new Error('Expected at least one packaged binary')
const roots = new Set()
for (const dir of [homedir(), process.cwd(), process.env.CARGO_HOME].filter(Boolean)) {
  roots.add(resolve(dir))
  roots.add(await realpath(dir))
}
for (const file of files) {
  const data = await readFile(file)
  for (const root of roots) {
    if (root.length < 4) continue
    const variants = new Set([root, root.replaceAll('\\', '/')])
    for (const prefix of variants) {
      for (const encoding of ['utf8', 'utf16le']) {
        if (data.includes(Buffer.from(prefix, encoding))) {
          console.error('Local build path found in executable. Do not distribute this build.')
          process.exit(1)
        }
      }
    }
  }
}
console.log('No local home or project paths detected in', files.length, 'executable(s)')
