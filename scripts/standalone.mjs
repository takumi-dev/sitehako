// Inline the production bundle for a file-based demo or the optional macOS shell.
import { readFile, writeFile } from 'node:fs/promises'
const read = (p) => readFile(p, 'utf8')
let html = await read('dist/index.html')
const js = await read('dist' + html.match(/src="(\/assets\/[^"]+js)"/)[1])
const css = await read('dist' + html.match(/href="(\/assets\/[^"]+css)"/)[1])
const logo =
  'data:image/svg+xml;base64,' + Buffer.from(await read('dist/mark.svg')).toString('base64')
html = html
  .replace(/<script[^>]*><\/script>/, '')
  .replace(/<link rel="stylesheet"[^>]*>/, () => '<style>' + css + '</style>')
  .replace(
    '</body>',
    () => '<script type="module">' + js.replaceAll('</script', '<\\/script') + '</script></body>',
  )
  .replaceAll('/mark.svg', logo)
await writeFile('dist/standalone.html', html)
