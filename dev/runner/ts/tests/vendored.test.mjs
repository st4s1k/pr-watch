// The bundled files' look after a tests job run (runner/ts/vendored.ts) on a made-up world: a fake scanner answer with
// one hole queues one bug item naming the library, version, fixed version and advisory; none queues nothing; no
// OSV-Scanner is one line; and every file in the real dashboard/vendor/ is in its list.
// Run alone: node --no-warnings --test runner/ts/tests/vendored.test.mjs
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { test } from 'node:test'
import { holesOf, lockOf, unlisted, vendorLook } from '../vendored.ts'

const listed = [{ file: 'xterm.js', package: '@xterm/xterm', version: '6.0.0' }]
const hole = JSON.stringify({ results: [{ packages: [{ package: { name: '@xterm/xterm', version: '6.0.0' }, vulnerabilities: [
  { id: 'GHSA-1', summary: 'Bad thing.', affected: [{ ranges: [{ events: [{ introduced: '0' }, { fixed: '6.0.1' }] }] }] }] }] }] })

const world = (osv) => {
  const w = {
    said: [], added: [],
    say: (l) => w.said.push(l),
    add: (item, lane) => (w.added.push([item, lane]), { ok: true, said: 'queued' }),
    vendorFiles: () => ({ listed, files: ['xterm.js', 'LICENSE-xterm'] }),
    osv: (lock) => (w.lock = lock, osv),
  }
  return w
}

test('one hole queues one bug item with the library, version, fixed version and advisory', () => {
  const w = world({ json: hole })
  vendorLook(w, 'v1.2.0')
  assert.equal(w.added.length, 1)
  const [item, lane] = w.added[0]
  assert.equal(lane, 'bugs')
  assert.match(item.title, /@xterm\/xterm 6\.0\.0.*GHSA-1/)
  assert.match(item.text, /Fixed in 6\.0\.1/)
  assert.equal(JSON.parse(w.lock).packages['node_modules/@xterm/xterm'].version, '6.0.0')
})

test('no hole queues nothing; no scanner is one line; a failure is one line', () => {
  const none = world({ json: '{"results":[]}' })
  vendorLook(none, 'v1.2.0')
  assert.equal(none.added.length, 0)
  const gone = world({ missing: true })
  vendorLook(gone, 'v1.2.0')
  assert.deepEqual(gone.said, ['osv v1.2.0: OSV-Scanner is not installed, vendor files not checked'])
  const bad = world({ failed: 'exit 127' })
  vendorLook(bad, 'v1.2.0')
  assert.match(bad.said[0], /failed, exit 127/)
})

test('a vendored file missing from the list is said', () => {
  const w = world({ json: '{}' })
  w.vendorFiles = () => ({ listed, files: ['xterm.js', 'new.js'] })
  vendorLook(w, 'v1.2.0')
  assert.match(w.said[0], /not in dashboard\/vendor\/VENDORED\.json: new\.js/)
})

test('holesOf and lockOf read a fix-less hole and a list', () => {
  assert.equal(holesOf(hole.replace('"fixed":"6.0.1"', '"x":1'))[0].fixed, 'none yet')
  assert.ok(lockOf(listed).includes('"lockfileVersion": 3'))
})

test('every file in dashboard/vendor/ is in its list', () => {
  const dir = new URL('../../../../dashboard/vendor/', import.meta.url)
  const list = JSON.parse(readFileSync(new URL('VENDORED.json', dir), 'utf8'))
  assert.deepEqual(unlisted(readdirSync(dir), list), [])
})
