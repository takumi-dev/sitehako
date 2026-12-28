import { readFileSync, writeFileSync } from 'node:fs'
function chunk(key, data) {
  const header = Buffer.alloc(8)
  header.write(key)
  header.writeUInt32BE(8 + data.length, 4)
  return Buffer.concat([header, data])
}
const types = ['icp4', 'icp5', 'ic07', 'ic08', 'ic09', 'ic11', 'ic12', 'ic13', 'ic14', 'ic10']
const records = types.map((type, i) => {
  const n = [16, 32, 128, 256, 512][i % 5]
  const name = 'icon_' + n + 'x' + n + (i >= 5 ? '@2x' : '') + '.png'
  return chunk(type, readFileSync(process.argv[2] + '/' + name))
})
writeFileSync(process.argv[3], chunk('icns', Buffer.concat(records)))
