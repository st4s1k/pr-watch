// A picture's words show no real names (pictures/realwords.ts): a team's ticket key, a listed word, a login or name
// from PR Watch's authors.json is found and named with its half; the built half's can be blurred, then the picture is
// read again. Found 2026-10-13: redrawn tests/looks/ pictures kept a teammate's login and real data. The Swift tools
// are made up here (no picture is read for real); swifttool.mjs builds the real ones once, with a made-up swiftc.
// Run by node's own test runner:
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { chmodSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { BUILT, check, Failed, MOCKUP, pattern, said, WHOLE } from '../../../pictures/realwords.ts'
import { run } from '../../../pictures/swifttool.mjs'
import { tempDir } from './tempdir.mjs'

const PAIRS = [['bsilva', 'dora-ivy'], ['Bruno Silva', 'Dora Ivy'], ['comet', 'api'], ['jobs', 'jobs']]
const PNG = '/p/item.png'
const NAME_LINE = ['Mockup · mock.png', 612, 48]   // every side-by-side picture has it; the reader reads it

const matches = (text, pairs = PAIRS) => text.match(new RegExp(pattern(pairs), 'g')) ?? []

// The made-up Swift tools: the picture's lines as [text, x, y], 10 px a letter and 20 px high (the mockup's name line
// too, unless told). The reader finds the pattern it is given; the blur drops each line a box touches (none when
// <keeps>); each call in w.read and w.blurred
function swift(rows, { nameLine = true, fail = false, keeps = false } = {}) {
  let lines = [...rows, ...(nameLine ? [NAME_LINE] : [])].map(([text, x, y]) => ({ text, x, y, w: 10 * text.length, h: 20 }))
  const w = { read: [], blurred: [] }
  w.tool = (name, args, given = '') => {
    if (name === 'readwords') {
      if (fail) throw new Failed('readwords: Vision is not there')
      w.read.push(args[0])
      return lines.flatMap((l) => [...l.text.matchAll(new RegExp(given.trim(), 'g'))].map((m) =>
        JSON.stringify({ word: m[0], x: l.x + 10 * m.index, y: l.y, w: 10 * m[0].length, h: l.h }))).join('\n') + '\n'
    }
    w.blurred.push(args.join(' '))
    const boxes = args.slice(1).map((b) => b.split(',').map(Number))
    const touched = (l, [x, y, bw, bh]) => x < l.x + l.w && l.x < x + bw && y < l.y + l.h && l.y < y + bh
    if (!keeps) lines = lines.filter((l) => !boxes.some((b) => touched(l, b)))
    return ''
  }
  return w
}

test("a team's ticket key is found and the gallery's own keys are not", () => {
  assert.deepEqual(matches('[XYZ-4672] waits for QRS-023 · API-12, ABC-3, PAY-12, UTF-8, SHA-256, ADR-019'), ['XYZ-4672', 'QRS-023'])
})

test('a real word is found in any case, only whole or as one part of a CamelCase name; its own neutral one is not real', () => {
  assert.deepEqual(matches('by BSILVA · Bruno Silva · bruno silva · bsilvan · comets · comet #195'),
    ['BSILVA', 'Bruno Silva', 'bruno silva', 'comet'])
  const words = [['invoice', 'ledger'], ['orders', 'jobs']]
  assert.deepEqual(matches('InvoiceGradingConfig.java · nxtInvoice · borders', words), ['Invoice', 'Invoice'])
  assert.deepEqual(matches('v2Invoice · Invoice2 · ORDERSService · Invoices · nxtinvoice', words), ['Invoice', 'Invoice', 'ORDERS'])
  assert.deepEqual(matches('jobs · api · dora-ivy · Dora Ivy'), [])
})

test("the mockup's name line is found too", () => {
  assert.deepEqual(matches('Mockup · mock.png · 200 px wide', []), ['Mockup ·'])
  assert.deepEqual(matches('Mockup • mock.png', []), ['Mockup •'])
  assert.deepEqual(matches('Mockups · a Mockup', []), [])
})

test('each word is named once with its half, from the top', () => {
  const w = swift([['comet #195 by bsilva', 600, 90], ['XYZ-4672 waits', 100, 40], ['XYZ-4672 waits', 100, 40], ['bsilva', 700, 40]])
  assert.deepEqual(check(w.tool, PNG, PAIRS, 500), [['XYZ-4672', BUILT], ['bsilva', MOCKUP], ['comet', MOCKUP]])
})

test("with no edge the mockup's name line says where its half starts; with none the picture is one part", () => {
  let w = swift([['Built · built.png', 48, 48], ['Mockup · mock.png · names made neutral', 612, 48],
    ['Mockup · not the name line', 100, 300], ['XYZ-1', 100, 120], ['bsilva', 640, 120]], { nameLine: false })
  assert.deepEqual(check(w.tool, PNG, PAIRS), [['XYZ-1', BUILT], ['bsilva', MOCKUP]])
  w = swift([['XYZ-1', 100, 120]], { nameLine: false })
  assert.deepEqual(check(w.tool, PNG, PAIRS), [['XYZ-1', WHOLE]])
  assert.deepEqual(check(swift([['API-1 waits for dora-ivy · api #195', 100, 120]]).tool, PNG, PAIRS), [])
})

test("a picture just drawn whose name line does not read was not read; a reader that fails says why", () => {
  assert.throws(() => check(swift([['XYZ-1', 100, 120]], { nameLine: false }).tool, PNG, PAIRS, 480),
    (e) => e instanceof Failed && e.message.includes('its name line "Mockup · …" did not read'))
  assert.throws(() => check(swift([], { fail: true }).tool, PNG, PAIRS), /readwords: Vision is not there/)
})

test("blur hides the built half's words, cut at the edge, and reads again; never the mockup half's", () => {
  let w = swift([['XYZ-1', 100, 120], ['a comet', 420, 160], ['bsilva', 640, 120]])
  assert.deepEqual(check(w.tool, PNG, PAIRS, 480, true), [['bsilva', MOCKUP]])
  assert.deepEqual(w.blurred, [`${PNG} 100,120,50,20 440,160,40,20`])
  assert.equal(w.read.length, 2)
  w = swift([['bsilva', 640, 120]])
  assert.deepEqual(check(w.tool, PNG, PAIRS, 480, true), [['bsilva', MOCKUP]])
  assert.deepEqual([w.blurred, w.read.length], [[], 1])
})

test('a word the blur cannot hide is blurred at most three times and still named', () => {
  const w = swift([['XYZ-1', 100, 120]], { keeps: true })
  assert.deepEqual(check(w.tool, PNG, PAIRS, 480, true), [['XYZ-1', BUILT]])
  assert.deepEqual([w.blurred.length, w.read.length], [3, 4])
})

test('the refusal names the picture, each word and its half', () => {
  assert.equal(said([['XYZ-1', BUILT]], 'tests/looks/a.png'),
    "tests/looks/a.png still shows real words, and PR Watch's tracked files keep none:\n  XYZ-1, in the built half")
})

const SWIFTC = `#!/bin/bash
echo "$@" >> "$FAKE_SWIFTC_LOG"
[ -n "$FAKE_SWIFTC_FAIL" ] && { echo "error: cannot find Vision" >&2; exit 1; }
out=\${@: -1}
printf '#!/bin/bash\\necho built "$@"\\n' > "$out" && chmod +x "$out"
`

test("a Swift tool is built once into its cache, named by its source's hash, again when its source changes; one that does not build says why", (t) => {
  const dir = tempDir(t, 'swifttool')
  const cache = join(dir, 'cache')
  mkdirSync(join(dir, 'bin'))
  writeFileSync(join(dir, 'bin', 'swiftc'), SWIFTC)
  chmodSync(join(dir, 'bin', 'swiftc'), 0o755)
  const before = { ...process.env }
  t.after(() => {
    for (const k of ['PATH', 'FAKE_SWIFTC_LOG', 'FAKE_SWIFTC_FAIL', 'SWIFT_TOOLS']) {
      if (before[k] === undefined) delete process.env[k]
      else process.env[k] = before[k]
    }
  })
  Object.assign(process.env, { PATH: `${join(dir, 'bin')}:${process.env.PATH}`, FAKE_SWIFTC_LOG: join(dir, 'swiftc.log') })
  delete process.env.SWIFT_TOOLS
  writeFileSync(join(dir, 'tool.swift'), 'let a = 1\n')
  const builds = () => readFileSync(join(dir, 'swiftc.log'), 'utf8').split('\n').filter(Boolean).length
  assert.equal(run('tool', ['a.png'], 'XYZ', dir, cache), 'built a.png\n')
  assert.equal(run('tool', ['b.png'], '', dir, cache), 'built b.png\n')
  assert.equal(builds(), 1)
  writeFileSync(join(dir, 'tool.swift'), 'let a = 2\n')
  run('tool', ['c.png'], '', dir, cache)
  assert.equal(builds(), 2)
  assert.equal(readdirSync(cache).filter((n) => n.startsWith('tool-')).length, 2)
  writeFileSync(join(dir, 'tool.swift'), 'let a = 3\n')
  process.env.FAKE_SWIFTC_FAIL = '1'
  assert.throws(() => run('tool', ['a.png'], '', dir, cache), (e) => e instanceof Failed &&
    e.message === 'tool.swift does not build: error: cannot find Vision')
  assert.equal(readdirSync(cache).length, 2)        // nothing of the failed build
})
