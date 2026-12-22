import { Resvg } from '@resvg/resvg-js'
import fs from 'node:fs'
const png = fs.readFileSync('public/mascot.png').toString('base64')
const artwork = '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1024" height="1024"><image width="1024" height="1024" xlink:href="data:image/png;base64,' + png + '"/></svg>'
const sizes = [16, 32, 48, 64, 128, 256]
const h = Buffer.alloc(6 + 16 * sizes.length)
h[2] = 1
h[4] = sizes.length
let offset = h.length
const list = sizes.map((width, i) => {
  const data = new Resvg(artwork, { fitTo: { mode: 'width', value: width } })
    .render()
    .asPng()
  const p = 6 + 16 * i
  h[p] = h[p + 1] = width % 256
  h[p + 4] = 1
  h[p + 6] = 32
  h.writeUInt32LE(data.length, p + 8)
  h.writeUInt32LE(offset, p + 12)
  offset += data.length
  return data
})
fs.mkdirSync('src-tauri/icons', { recursive: true })
fs.writeFileSync('src-tauri/icons/icon.ico', Buffer.concat([h, ...list]))
