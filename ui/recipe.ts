// The standalone demo generates a POSIX shell recipe for the same two passes.
const selectPages = `const fs = require("node:fs")
const base = new URL(process.argv[1])
const host = u => u.hostname.replace(/^www\\./, "")
const pages = new Set()
for (const row of JSON.parse(fs.readFileSync("discovery.json", "utf8")).results) {
  if (row.type !== 1 || !(row.status >= 200 && row.status < 300)) continue
  if (/[\\x00-\\x1f\\x7f\\\\]/.test(row.url)) throw Error("Invalid URL")
  const u = new URL(row.url)
  if (!["https:", "http:"].includes(u.protocol) || host(u) !== host(base) ||
      u.port !== base.port || u.username || u.password) continue
  u.hash = ""
  pages.add(u.href)
  if (pages.size === Number(process.argv[2])) break
}
if (!pages.size) throw Error("No HTML pages")
fs.writeFileSync("pages.txt", [...pages].join("\\n"), {flag:"wx"})`

export function recipe(url: string, limit: number, depth: string, options: string[]) {
  const quote = (s: string) => "'" + s.replaceAll("'", "'\\''") + "'"
  const common = ['--workers=2', '--max-reqs-per-sec=3', '--no-cache']
  const command = (args: string[]) => 'siteone-crawler ' + [...args, ...common].map(quote).join(' ')
  const single = depth === '0' || limit === 1
  const player = '(?:(?:www\\.)?youtube(?:-nocookie)?\\.com/embed/|player\\.vimeo\\.com/video/)'
  const embeds = options.includes('--offline-export-dir=site') ? [
    '--ignore-regex=(?i)^(?:https?:)?//' + player,
    '--replace-content=~(\\b(?:data-)?src\\s*=\\s*["\']?)(?://|http://)(' + player + ')~i -> ${1}https://$2',
  ] : []
  const save = command([
    single ? '--url=' + url : '--url-list=pages.txt',
    '--single-page',
    '--max-queue-length=2147483647',
    '--max-visited-urls=2147483647',
    ...options,
    ...embeds,
  ])
  if (single) return save
  const discover = command([
    '--url=' + url, '--disable-all-assets', '--max-visited-urls=' + limit,
    '--max-queue-length=' + limit, '--output-json-file=discovery.json',
    ...(depth === '10' ? [] : ['--max-depth=' + depth]),
  ])
  return [discover, 'node -e ' + quote(selectPages) + ' ' + quote(url) + ' ' + limit, save].join(' &&\n')
}
