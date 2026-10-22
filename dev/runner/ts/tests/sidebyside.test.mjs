// run-queue.sh side-by-side (pictures/sidebyside.ts, side-by-side.mjs): a picture's size in CSS px comes from its dpi
// (144 dpi: a 2x shot), the shot gets 144 dpi once, a clip must be inside the mockup. The finished picture is refused
// while its built half shows a real word, naming it, and nothing is written; --blur-built blurs it; a failed shot
// keeps the earlier picture and leaves no file. Chrome and the Swift tools are made up here: nothing is shot or read
// for real. Run by node's own test runner:
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { chmodSync, existsSync, readdirSync, readFileSync, writeFileSync, mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { test } from 'node:test'
import { crc32, deflateSync } from 'node:zlib'
import { clipOf, figure, kept, pngSize, Stop, withDpi } from '../../../pictures/sidebyside.ts'
import { tempDir } from './tempdir.mjs'

const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))

// A real PNG of that size, black; at that dpi when given (a pHYs chunk, as sips writes it)
function png(width, height, dpi) {
  const chunk = (kind, data) => {
    const body = Buffer.concat([Buffer.from(kind), data])
    const n = Buffer.alloc(4)
    n.writeUInt32BE(data.length)
    const c = Buffer.alloc(4)
    c.writeUInt32BE(crc32(body))
    return Buffer.concat([n, body, c])
  }
  const head = Buffer.alloc(13)
  head.writeUInt32BE(width, 0)
  head.writeUInt32BE(height, 4)
  head[8] = 8
  head[9] = 2
  const perMetre = Buffer.alloc(9)
  perMetre.writeUInt32BE(Math.round(dpi / 0.0254), 0)
  perMetre.writeUInt32BE(Math.round(dpi / 0.0254), 4)
  perMetre[8] = 1
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk('IHDR', head),
    ...(dpi ? [chunk('pHYs', perMetre)] : []), chunk('IDAT', deflateSync(Buffer.alloc((1 + 3 * width) * height))),
    chunk('IEND', Buffer.alloc(0))])
}

test('the scale comes from the dpi, or the one given; a file that is not a PNG is named', () => {
  for (const [dpi, size] of [[null, [60, 30]], [72, [60, 30]], [144, [30, 15]], [216, [20, 10]]]) {
    assert.deepEqual(pngSize(png(60, 30, dpi), 'p.png'), size, `${dpi} dpi`)
  }
  assert.deepEqual(pngSize(png(400, 160), 'p.png', 2), [200, 80])
  assert.throws(() => pngSize(Buffer.from('text'), 'built.png'), (e) => e instanceof Stop && e.message === 'built.png: not a PNG')
})

test('the shot gets 144 dpi once, right after IHDR, the rest kept', () => {
  const data = Buffer.from(withDpi(png(4, 2, 72), 144, crc32))
  assert.equal(data.toString('latin1').split('pHYs').length, 2)
  assert.equal(data.indexOf('pHYs'), 8 + 25 + 4)
  assert.deepEqual(pngSize(data, 'p.png'), [2, 1])
  assert.ok(data.subarray(-12).equals(png(4, 2).subarray(-12)))
})

test('a clip must be inside the mockup and given as X,Y,W,H; a redraw no wider than the earlier picture', () => {
  const mock = { file: 'mock.png', data: '', size: [200, 80] }
  assert.deepEqual(clipOf('20, 10,150,60'), [20, 10, 150, 60])
  for (const clip of ['0,0,10', 'a,b,c,d']) assert.throws(() => clipOf(clip), /give X,Y,W,H in CSS px/)
  assert.throws(() => figure('Mockup', mock, { clip: [100, 10, 150, 60] }), /--mockup-clip 100,10,150,60 is not inside the mockup \(200 x 80 px\)/)
  assert.equal(figure('Mockup', mock, { clip: [20, 10, 150, 60] })[1], 248)   // as wide as its name line
  assert.throws(() => kept({ file: '/x/item.png', data: '', size: [600, 200] }, 800, 'built.png'), /--redraw 800: item.png is 600 px wide/)
  assert.deepEqual(kept({ file: '/x/item.png', data: '', size: [600, 200] }, 300, 'built.png').slice(1), [300, 152])
})

test('the name lines show the files with neutral names', () => {
  const [html] = figure('Built', { file: '/x/Bruno-card.png', data: '', size: [200, 100] }, { pairs: [['Bruno', 'Lena']] })
  assert.ok(html.includes('Built · Lena-card.png · 200 px wide'))
  assert.ok(figure('Mockup', { file: '/x/XYZ-12-mock.png', data: '', size: [200, 80] }, {})[0].includes('Mockup · API-12-mock.png'))
})

const CHROME = `#!${process.execPath}
const fs = require('fs')
const { deflateSync, crc32 } = require('zlib')
const arg = Object.fromEntries(process.argv.slice(2).map((a) => [a.split('=')[0], a.split('=').slice(1).join('=')]))
const page = process.argv.slice(2).find((a) => a.startsWith('file://')).slice(7)
if (process.env.FAKE_FAIL === require('path').basename(page)) process.exit(1)   // Chrome stops with nothing written
const [w, h] = arg['--window-size'].split(',').map((n) => 2 * Number(n))         // a 2x shot of the window, black
const chunk = (kind, data) => {
  const body = Buffer.concat([Buffer.from(kind), data]); const n = Buffer.alloc(4); n.writeUInt32BE(data.length)
  const c = Buffer.alloc(4); c.writeUInt32BE(crc32(body)); return Buffer.concat([n, body, c])
}
const head = Buffer.alloc(13); head.writeUInt32BE(w, 0); head.writeUInt32BE(h, 4); head[8] = 8; head[9] = 2
fs.writeFileSync(arg['--screenshot'], Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
  chunk('IHDR', head), chunk('IDAT', deflateSync(Buffer.alloc((1 + 3 * w) * h))), chunk('IEND', Buffer.alloc(0))]))
`
const READER = `#!${process.execPath}
const fs = require('fs')
const pattern = new RegExp(fs.readFileSync(0, 'utf8').trim(), 'g')
for (const l of JSON.parse(fs.readFileSync(process.env.FAKE_WORDS, 'utf8'))) {
  for (const m of l.text.matchAll(pattern)) console.log(JSON.stringify({ word: m[0], x: l.x + 10 * m.index, y: l.y, w: 10 * m[0].length, h: 20 }))
}
`
const BLUR = `#!${process.execPath}
const fs = require('fs')
fs.appendFileSync(process.env.FAKE_WORDS + '.blurred', process.argv.slice(3).join(' ') + '\\n')
const boxes = process.argv.slice(3).map((b) => b.split(',').map(Number))
const touched = (l, [x, y, w, h]) => x < l.x + 10 * l.text.length && l.x < x + w && y < l.y + 20 && l.y < y + h
const lines = JSON.parse(fs.readFileSync(process.env.FAKE_WORDS, 'utf8'))
fs.writeFileSync(process.env.FAKE_WORDS, JSON.stringify(lines.filter((l) => !boxes.some((b) => touched(l, b)))))
`

// A folder with a built shot, a mockup and its page, made-up Chrome and Swift tools, this Mac's words. side() runs the
// tool there: <rows> the picture's words ([text, x, y]; the mockup's name line too), <built> its first picture, <args>
// more arguments, <fail> the page the made-up Chrome stops on
function folder(t) {
  const dir = tempDir(t, 'sidebyside')
  const write = (name, data, mode) => {
    mkdirSync(join(dir, name, '..'), { recursive: true })
    writeFileSync(join(dir, name), data)
    if (mode) chmodSync(join(dir, name), mode)
    return join(dir, name)
  }
  const env = { ...process.env, CHROME: write('chrome', CHROME, 0o755), SWIFT_TOOLS: join(dir, 'swift'),
    FAKE_WORDS: join(dir, 'lines.json'), NEUTRAL_WORDS: write('words.txt', 'Bruno = Lena\n'),
    NEUTRAL_CONFIG: write('config.json', JSON.stringify({ me: 'jdoe' })) }
  write('swift/readwords', READER, 0o755)
  write('swift/blurboxes', BLUR, 0o755)
  write('built.png', png(200, 100))
  write('mock.png', png(400, 160, 144))
  write('mock.html', '<html><head></head><body>XYZ-3937 by jdoe · Bruno</body></html>')
  const looks = join(dir, 'repo', 'tests', 'looks')
  const out = join(looks, 'item.png')
  const side = ({ rows = [], built = join(dir, 'built.png'), args = [], fail = '' } = {}) => {
    write('lines.json', JSON.stringify([...rows, ['Mockup · mock.png', 612, 48]].map(([text, x, y]) => ({ text, x, y }))))
    return spawnSync(process.execPath, ['--no-warnings', CLI, 'side-by-side', built, join(dir, 'mock.png'), '--out', out, ...args],
      { env: { ...env, FAKE_FAIL: fail }, encoding: 'utf8' })
  }
  return { dir, out, side, looks: () => (existsSync(looks) ? readdirSync(looks).sort() : []), write }
}

test("a built half with a team's key is refused, naming it, and nothing is written; --blur-built blurs it", (t) => {
  const { dir, out, side, looks } = folder(t)
  const rows = [['waits for XYZ-1', 100, 160], ['API-1 by dora-ivy', 640, 160]]
  let ran = side({ rows })
  assert.equal(ran.status, 1)
  assert.ok(ran.stderr.includes("side-by-side: The picture still shows real words, and PR Watch's tracked files keep none:\n" +
    '  XYZ-1, in the built half\nA word in the built half'), ran.stderr)
  assert.deepEqual(looks(), [])
  ran = side({ rows, args: ['--blur-built'] })
  assert.equal(ran.status, 0, ran.stderr)
  assert.equal(ran.stdout, out + '\n')
  assert.equal(readFileSync(join(dir, 'lines.json.blurred'), 'utf8'), '200,160,50,20\n')
  assert.deepEqual(looks(), ['item.png'])
})

test('a failed shot keeps the earlier picture and leaves no files', (t) => {
  const { out, side, looks, write } = folder(t)
  const before = png(1200, 400, 144)
  write('repo/tests/looks/item.png', before)
  for (const fail of ['.item.png.html', '.item.png.mockup.png.html']) {     // the picture's shot, the mockup's copy
    const ran = side({ built: out, args: ['--redraw', '300'], fail })
    assert.equal(ran.status, 1, fail)
    assert.match(ran.stderr, /no screenshot written/)
    assert.ok(readFileSync(out).equals(before))
    assert.deepEqual(looks(), ['item.png'])
  }
})
