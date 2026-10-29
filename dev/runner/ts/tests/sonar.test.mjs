// The SonarQube look after a tests job run (runner/ts/sonar.ts) on a made-up world: a seen file of 2 keys and a scan of
// 3 queues exactly the 2 new reliability and security ones (the maintainability one is only counted), a second run
// on a new commit queues none, no seen file sets the baseline, Docker down says one line and queues none, a key the queue
// refused is tried again, the same main is not scanned twice, and a page after the CLI's banner reads.
// Run alone: node --no-warnings --test runner/ts/tests/sonar.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { falsePositives, issuesOf, laneOf, scanError, sonarItem, sonarLook } from '../sonar.ts'

const issue = (key, quality = 'SECURITY', file = 'bin/x.py') => ({ key, rule: 'python:S1', file, line: 7, message: 'bad', quality })

function world({ seen = null, scanned = {}, found = [], head = 'c1', refuse = [], msgs = [], failMark = false } = {}) {
  const w = {
    said: [], added: [], lines: [], marked: [], saved: null, stored: seen && { ...seen }, scans: 0,
    now: () => new Date(2026, 9, 25, 10, 5),
    say: (l) => w.said.push(l),
    mainCommit: () => head,
    seen: () => w.stored,
    saveSeen: (s) => { w.saved = s; w.stored = s },
    scan: () => (w.scans++, scanned),
    issues: () => found,
    maintainability: () => 412,
    add: (item, lane) => {
      w.added.push([item, lane])
      return refuse.includes(item.name) ? { ok: false, said: 'refused' } : { ok: true, said: 'queued' }
    },
    sonarLine: (t) => w.lines.push(t),
    messages: () => msgs,
    markFalse: (k, why) => { if (failMark) throw new Error('403\nmore'); w.marked.push([k, why]) },
  }
  return w
}

test('3 new issues in 2 files make one item with two file groups; the maintainability one is only counted', async () => {
  const w = world({ seen: { keys: ['a', 'b'], commit: 'c0', at: '' }, found: [issue('a'), issue('b'), issue('n1', 'SECURITY'), issue('n3', 'RELIABILITY', 'bin/x.py'), issue('n2', 'RELIABILITY', 'bin/y.py')] })
  await sonarLook(w, 'v1.2.0')
  assert.equal(w.added.length, 1)
  const [item, lane] = w.added[0]
  assert.equal(lane, 'bugs')
  assert.equal(item.title, 'SonarQube: 3 new findings on v1.2.0.')
  assert.deepEqual(item.text.match(/^\*\*bin\/\w\.py\*\*$/gm), ['**bin/x.py**', '**bin/y.py**'])
  assert.deepEqual(w.lines, ['3 new queued, 412 maintainability'])
  assert.deepEqual(w.saved.keys, ['a', 'b', 'n1', 'n3', 'n2'])
})

test('tools and bugs issues go to their own lane, one item each', async () => {
  const w = world({ seen: { keys: [], commit: 'c0', at: '' }, found: [issue('n1'), issue('n2', 'RELIABILITY', 'dev/runner/x.ts')] })
  await sonarLook(w, 'v1.2.0')
  assert.deepEqual(w.added.map(([i, lane]) => [i.name, lane]), [['sonar-v1-2-0-bugs', 'bugs'], ['sonar-v1-2-0-tools', 'tools']])
})

test('an issue under dev/specs/ or dev/mockups/ is never queued, and is kept as seen', async () => {
  const w = world({ seen: { keys: [], commit: 'c0', at: '' }, found: [issue('s1', 'SECURITY', 'dev/specs/a.html'), issue('m1', 'SECURITY', 'dev/mockups/b.html')] })
  await sonarLook(w, 'v1.2.0')
  assert.deepEqual([w.added.length, w.saved.keys, w.lines], [0, ['s1', 'm1'], ['0 new queued, 412 maintainability']])
})

test('a second run on a new commit queues none', async () => {
  const w = world({ seen: { keys: ['a'], commit: 'c0', at: '' }, found: [issue('a'), issue('n1')] })
  await sonarLook(w, 'v1.2.0')
  w.mainCommit = () => 'c2'
  await sonarLook(w, 'v1.2.1')
  assert.equal(w.added.length, 1)
  assert.equal(w.scans, 2)
  assert.equal(w.lines[1], '0 new queued, 412 maintainability')
})

test('no seen file queues none and writes the baseline', async () => {
  const w = world({ found: [issue('a'), issue('b')] })
  await sonarLook(w, 'v1.2.0')
  assert.equal(w.added.length, 0)
  assert.deepEqual(w.saved.keys, ['a', 'b'])
  assert.deepEqual(w.lines, ['baseline set, 412 maintainability'])
  assert.ok(w.said.includes('sonar: baseline set, 2 issues'))
})

test('Docker down logs one line, queues none, and the line says skipped, Docker down', async () => {
  const w = world({ scanned: { skipped: 'Docker not running' }, found: [issue('n1')], seen: { keys: [], commit: 'c0', at: '' } })
  await sonarLook(w, 'v1.2.0')
  assert.deepEqual(w.said, ['sonar: skipped, Docker not running'])
  assert.deepEqual(w.lines, ['skipped, Docker down'])
  assert.equal(w.added.length, 0)
})

test('SonarQube down: the line says so; a failed scan says scan failed', async () => {
  const a = world({ scanned: { skipped: 'SonarQube not running' } })
  await sonarLook(a, 'v1.2.0')
  assert.deepEqual(a.lines, ['skipped, SonarQube down'])
  const b = world({ scanned: { failed: 'scanner broke\nmore' } })
  await sonarLook(b, 'v1.2.0')
  assert.deepEqual([b.said, b.lines], [['sonar: failed, scanner broke'], ['scan failed']])
})

test('a server that does not answer after the scan: one line, queues none', async () => {
  const w = world({ seen: { keys: [], commit: 'c0', at: '' } })
  w.issues = () => { throw new Error('connection refused\nmore') }
  await sonarLook(w, 'v1.2.0')
  assert.deepEqual([w.said, w.lines, w.added.length, w.saved], [['sonar: failed, connection refused'], ['scan failed'], 0, null])
})

test('a key refused by add is not saved, so the next scan queues it', async () => {
  const w = world({ seen: { keys: [], commit: 'c0', at: '' }, found: [issue('n1')], refuse: ['sonar-v1-2-0-bugs'] })
  await sonarLook(w, 'v1.2.0')
  assert.deepEqual(w.saved.keys, [])
  w.mainCommit = () => 'c2'
  w.add = (item) => (w.added.push([item]), { ok: true, said: 'queued' })
  await sonarLook(w, 'v1.2.1')
  assert.deepEqual(w.saved.keys, ['n1'])
})

test('the same main commit is not scanned again', async () => {
  const w = world({ seen: { keys: [], commit: 'c1', at: '' }, found: [issue('n1')] })
  await sonarLook(w, 'v1.2.0')
  assert.deepEqual([w.scans, w.added.length, w.lines], [0, 0, []])
})

test('issuesOf reads a page after a banner; the project prefix goes', () => {
  const page = 'sonar CLI 1.0\n' + JSON.stringify({ total: 1, issues: [{ key: 'k1', rule: 'python:S2', component: 'pr-watch-build-x:bin/x.py', line: 3,
    message: 'm', impacts: [{ softwareQuality: 'RELIABILITY', severity: 'HIGH' }] }] })
  assert.deepEqual(issuesOf([page]), [{ key: 'k1', rule: 'python:S2', file: 'bin/x.py', line: 3, message: 'm', quality: 'RELIABILITY', hash: '' }])
})

test('an issue with several impacts reads as its reliability or security one', () => {
  const page = JSON.stringify({ issues: [{ key: 'k2', rule: 'r', component: 'pr-watch:a.py', line: 1, message: 'm',
    impacts: [{ softwareQuality: 'MAINTAINABILITY' }, { softwareQuality: 'RELIABILITY' }] }] })
  assert.equal(issuesOf([page])[0].quality, 'RELIABILITY')
})

test('an item: its name, title, text and lane', () => {
  const i = sonarItem([issue('k1', 'SECURITY', 'dev/a.ts')], 'v1.2.0', '2026-10-25 10:05', 'tools')
  assert.equal(i.name, 'sonar-v1-2-0-tools')
  assert.equal(i.title, 'SonarQube: 1 new finding on v1.2.0.')
  assert.match(i.text, /^\*\*SonarQube: 1 new finding on v1\.2\.0\.\*\* \*\(S · bug\)\* .*\n\*\*dev\/a\.ts\*\*\n- python:S1, line 7, security: bad\n$/s)
  assert.equal(laneOf('dev/a.ts'), 'tools')
  assert.equal(laneOf('bin/a.py'), 'bugs')
})

const fpMessage = (line = 7) => `Some item\n\nWhat changed.\n\nSonar false positive: python:S1 bin/x.py:${line}, why\nSonar: clean`

test('falsePositives reads the line out of a commit message', () => {
  const m = 'Item\n\nText.\n\nSonar false positive: typescript:S1854 dev/runner/ts/x.ts:12, kept for the log\nSonar: clean'
  assert.deepEqual(falsePositives([m, 'Other\n\nSonar: clean']),
    [{ rule: 'typescript:S1854', file: 'dev/runner/ts/x.ts', line: 12, why: 'kept for the log' }])
})

test('a named false positive is marked on the server and not queued', async () => {
  const w = world({ seen: { keys: ['a'], commit: 'c0', at: '' }, found: [issue('a'), issue('n1'), issue('n2', 'SECURITY', 'bin/y.py')], msgs: [fpMessage()] })
  await sonarLook(w, 'v1.2.0')
  assert.deepEqual(w.marked, [['n1', 'why']])
  assert.equal(w.added.length, 1)
  assert.match(w.added[0][0].text, /python:S1, line 7/)
  assert.ok(w.saved.keys.includes('n1'))
})

test('a false positive whose line moved still matches the one issue of its rule in that file', async () => {
  const w = world({ seen: { keys: [], commit: 'c0', at: '' }, found: [issue('n1')], msgs: [fpMessage(9)] })
  await sonarLook(w, 'v1.2.0')
  assert.deepEqual([w.marked, w.added.length], [[['n1', 'why']], 0])
})

test('a mark the server refuses queues the issue as before', async () => {
  const w = world({ seen: { keys: [], commit: 'c0', at: '' }, found: [issue('n1')], msgs: [fpMessage()], failMark: true })
  await sonarLook(w, 'v1.2.0')
  assert.equal(w.added.length, 1)
  assert.ok(w.said.some((l) => l.includes('not marked')))
})

test('the baseline scan reads no messages', async () => {
  const w = world({ found: [issue('n1')], msgs: [fpMessage()] })
  await sonarLook(w, 'v1.2.0')
  assert.deepEqual(w.marked, [])
})

test('two issues of the rule in the file and none on the named line: nothing is marked', async () => {
  const two = { ...issue('n2'), line: 20 }
  const w = world({ seen: { keys: [], commit: 'c0', at: '' }, found: [issue('n1'), two], msgs: [fpMessage(9)] })
  await sonarLook(w, 'v1.2.0')
  assert.deepEqual([w.marked, w.added.length], [[], 1])
})

test("a failed scan's output reports its first ERROR line, not a WARN or a stack line", () => {
  const text = 'WARN Failed to parse tsconfig x\n\tat org.sonar.Foo.bar(Foo.java:1)\nERROR Failed to get response from analysis\nERROR second\nINFO done'
  assert.equal(scanError(text), 'ERROR Failed to get response from analysis')
  const npm = '[INFO]  Bootstrapper: Platform: darwin arm64\n[WARN]  ScannerEngine: x\n[ERROR] ScannerEngine: Failed to get response\n[INFO]  done'
  assert.equal(scanError(npm), '[ERROR] ScannerEngine: Failed to get response')
  assert.equal(scanError('[WARN]  a\n[INFO]  b\nboom'), 'boom')
})

test('a scan with no ERROR line reports its first plain line, a clean scan none', () => {
  assert.equal(scanError('\tat org.sonar.X(X.java:1)\nboom\n'), 'boom')
  assert.equal(scanError(''), '')
})

test('a scan that started the stopped container says one line and goes on', () => {
  const w = world({ seen: { keys: [], commit: 'c0', at: '' }, scanned: { note: 'sonar: started its stopped container' } })
  sonarLook(w, 'v1')
  assert.ok(w.said.includes('sonar: started its stopped container'))
  assert.deepEqual(w.lines.filter((l) => /down|failed/.test(l)), [])
})
