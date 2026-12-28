// Reject local build paths without echoing them into the build log.
import { readFile, realpath } from 'node:fs/promises'
import { homedir } from 'node:os'
import { basename, resolve } from 'node:path'
import { containsBuildPath } from './build-path-policy.mjs'
const files = process.argv.slice(2)
if (!files.length) throw new Error('Expected at least one packaged binary')
const roots = new Set()
for (const dir of [homedir(), process.cwd(), process.env.CARGO_HOME].filter(Boolean)) {
  roots.add(resolve(dir))
  roots.add(await realpath(dir))
}
for (const file of files) {
  const data = await readFile(file)
  const upstream = process.env.RUNNER_ENVIRONMENT === 'github-hosted'
    && ['siteone-crawler', 'siteone-crawler.exe'].includes(basename(file))
  for (const root of roots) {
    if (root.length < 4) continue
    const variants = new Set([root, root.replaceAll('\\', '/')])
    for (const prefix of variants) {
      if (containsBuildPath(data, prefix, upstream)) {
        console.error('Local build path found in executable. Do not distribute this build.')
        process.exit(1)
      }
    }
  }
}
console.log('Build path checks passed for', files.length, 'executable(s)')
