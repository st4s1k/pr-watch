// The release after a push (runner/ts/release.ts) on a made-up world: minor with an **Added** in the Unreleased
// section, else patch, nothing without that section on top; its queue.log line; cut again when main moved under a cut
// that failed; a failed cut's log kept (releaselog.mjs, in a temp folder). The bash side: shipreal.test.mjs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { RECUTS, appUnreleased, bigger, nextVersion, releaseCut } from '../release.ts'
import { keepFailed, releaseLog } from '../releaselog.mjs'
import { runInto } from '../world.mjs'
import { POLL } from '../macwait.ts'
import { WAITS } from './mackit.mjs'
import { shipKit } from './shipkit.mjs'

const LOG = (unreleased) => `# Changelog\n\n## Unreleased\n\n${unreleased}\n## v1.2.3\n\n**Added**\n\n- Old.\n`

test('an **Added** in the Unreleased section: the next minor, else the next patch', () => {
  assert.equal(nextVersion('v1.2.3', LOG('**Added**\n\n- New.\n')), 'v1.3.0')
  assert.equal(nextVersion('v1.2.3', LOG('**Fixed**\n\n- A bug.\n')), 'v1.2.4')   // an older section's Added counts not
  assert.equal(nextVersion('v1.9.10', LOG('**Fixed**\n')), 'v1.9.11')
})

test('the kind wins over **Added**: patch and minor; a kind left empty falls back to **Added**', () => {
  assert.equal(nextVersion('v1.2.3', LOG('**Added**\n'), 'patch'), 'v1.2.4')
  assert.equal(nextVersion('v1.2.3', LOG('**Fixed**\n'), 'minor'), 'v1.3.0')
  assert.equal(nextVersion('v1.2.3', LOG('**Added**\n'), ''), 'v1.3.0')
  assert.equal(nextVersion('v1.2.3', '## v1.2.3\n', 'minor'), '')
  assert.equal(bigger('patch', ''), 'patch')
  assert.equal(bigger('patch', 'minor'), 'minor')
  assert.equal(bigger('minor', 'patch'), 'minor')
  assert.equal(bigger('', ''), '')
})

test('no Unreleased section on top: nothing to release; no tag yet: from v0.0.0', () => {
  assert.equal(nextVersion('v1.2.3', '# Changelog\n\n## v1.2.3\n\n**Added**\n'), '')
  assert.equal(nextVersion('v1.2.3', ''), '')
  assert.equal(nextVersion('', LOG('**Added**\n')), 'v0.1.0')
})

test('main fetched, the next version cut, said', () => {
  const w = shipKit()
  releaseCut(w)
  assert.deepEqual(w.steps, ['fetch', 'cut v1.3.0 at main0'])
  assert.deepEqual(w.said, ['  released v1.3.0'])
})

test('a cut that fails with main in place: not cut again, its log kept and named; nothing to release: no cut', () => {
  const w = shipKit()
  w.cuts = [false]
  releaseCut(w)
  assert.deepEqual(w.steps, ['fetch', 'cut v1.3.0 at main0', 'keep the log of v1.3.0', 'fetch'])
  assert.deepEqual(w.said, ['  release v1.3.0 failed (see /t/sessions/release-v1.3.0-failed-1146.log)'])
  const none = shipKit()
  none.changelog = '## v1.2.3\n'
  releaseCut(none)
  assert.deepEqual(none.steps, ['fetch'])
  assert.deepEqual(none.said,
    ['  nothing to release: CHANGELOG.md has no Unreleased section (it ships with the next release)'])
})

test('a diff of only dev/ and tests/: nothing to release, no cut', () => {
  const w = shipKit()
  w.shippedFiles = []
  releaseCut(w)
  assert.deepEqual(w.steps, ['fetch'])
  assert.deepEqual(w.said, ['  nothing to release: no file the app ships changed'])
})

test('a released cut clears the kind; a failed one keeps it', () => {
  const w = shipKit()
  w.kind = 'patch'
  releaseCut(w)
  assert.equal(w.said.at(-1), '  released v1.2.4')
  assert.equal(w.kind, '')
  const failed = shipKit()
  failed.kind = 'minor'
  failed.cuts = [false]
  releaseCut(failed)
  assert.equal(failed.kind, 'minor')
})

test('a cut that failed after its tag went out: the bump is spent', () => {
  const w = shipKit()
  w.kind = 'minor'
  w.cuts = [false]
  const cut = w.cut
  w.cut = (version, sha) => {
    w.tag = version
    return cut(version, sha)
  }
  releaseCut(w)
  assert.equal(w.kind, '')
})

test('nothing to release because no app file changed: the bump left is dropped', () => {
  const w = shipKit()
  w.kind = 'minor'
  w.shippedFiles = []
  releaseCut(w)
  assert.equal(w.kind, '')
})

test('appUnreleased: an app file changed and an Unreleased section on top', () => {
  const w = shipKit()
  w.shippedFiles = []
  assert.equal(appUnreleased(w, 'main0'), false)    // dev and tests only
  w.shippedFiles = ['dashboard/x.js']
  w.changelog = '## v1.2.3\n'
  assert.equal(appUnreleased(w, 'main0'), false)    // no section
  w.changelog = LOG('**Fixed**\n')
  assert.equal(appUnreleased(w, 'main0'), true)
})

test('a cut that fails once with main moved: cut again at the new head, its version read there, and released', () => {
  const w = shipKit()
  w.heads = ['main0', 'main1abcdef']
  w.cuts = [false]
  w.changelogAt = (sha) => (sha === 'main0' ? LOG('**Fixed**\n') : LOG('**Added**\n'))
  releaseCut(w)
  assert.deepEqual(w.steps, ['fetch', 'cut v1.2.4 at main0', 'keep the log of v1.2.4', 'fetch',
    'cut v1.3.0 at main1abcdef'])
  assert.deepEqual(w.said, ['  main moved during the cut: cut again at main1ab', '  released v1.3.0'])
})

test('a cut that failed after its own push (main on its release commit, its tag out): failed, no new cut', () => {
  const w = shipKit()
  w.heads = ['main0', 'release0']
  w.cuts = [false]
  const cut = w.cut
  w.cut = (version, sha) => {
    w.tag = version                                  // bin/release.sh pushed the tag, then its GitHub release failed
    return cut(version, sha)
  }
  releaseCut(w)
  assert.deepEqual(w.steps, ['fetch', 'cut v1.3.0 at main0', 'keep the log of v1.3.0', 'fetch'])
  assert.deepEqual(w.said, ['  release v1.3.0 failed (see /t/sessions/release-v1.3.0-failed-1146.log)'])
})

test('main moving under every cut: cut again at most 3 times, then the failed line', () => {
  const w = shipKit()
  w.heads = ['main0', 'main1', 'main2', 'main3', 'main4']
  w.cuts = [false, false, false, false]
  releaseCut(w)
  assert.equal(w.steps.filter((s) => s.startsWith('cut ')).length, RECUTS + 1)
  const again = (sha) => `  main moved during the cut: cut again at ${sha}`
  assert.deepEqual(w.said, [again('main1'), again('main2'), again('main3'),
    '  release v1.3.0 failed (see /t/sessions/release-v1.3.0-failed-1146.log)'])
})

test('a failed log survives the next cut of the same version; a second in the same minute gets its own name', () => {
  const t = mkdtempSync(join(tmpdir(), 'releaselog.'))
  try {
    const log = releaseLog(t, 'v1.3.0')
    assert.equal(log, join(t, 'sessions', 'release-v1.3.0.log'))
    const at = new Date(2026, 9, 9, 11, 46)
    runInto(log, 'sh', ['-c', 'echo main moved; exit 1'])
    const kept = keepFailed(log, at)
    assert.equal(kept, join(t, 'sessions', 'release-v1.3.0-failed-1146.log'))
    runInto(log, 'sh', ['-c', 'echo released'])
    assert.equal(readFileSync(kept, 'utf8'), 'main moved\n')
    assert.equal(readFileSync(log, 'utf8'), 'released\n')
    assert.equal(keepFailed(log, at), join(t, 'sessions', 'release-v1.3.0-failed-1146-2.log'))
    assert.equal(keepFailed(log, at), log)          // no log written: its own path
  } finally {
    rmSync(t, { recursive: true, force: true })
  }
})

test('a ticket session waits for the Mac: no cut until it ends, said once', () => {
  const w = shipKit()
  w.macs = [[WAITS], [WAITS], []]
  releaseCut(w)
  assert.deepEqual(w.steps, ['fetch', 'cut v1.3.0 at main0'])
  assert.deepEqual(w.slept, [POLL, POLL])
  assert.deepEqual(w.said, ['  holds: ABC-101 waits for the Mac since 13:17', '  goes on: no ticket waits', '  released v1.3.0'])
})

test('a cut runs no suite', () => {
  const w = shipKit()
  releaseCut(w)
  assert.equal(w.check, undefined)
  assert.deepEqual(w.steps, ['fetch', 'cut v1.3.0 at main0'])
})
