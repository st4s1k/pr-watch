// The release after a push (runner/ts/release.ts) on a made-up world: minor with an **Added** in the Unreleased
// section, else patch, nothing without that section on top; its queue.log line. The bash side: devboard/tests/
// test_shipping.py. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { nextVersion, releaseCut } from '../release.ts'
import { shipKit } from './shipkit.mjs'

const LOG = (unreleased) => `# Changelog\n\n## Unreleased\n\n${unreleased}\n## v1.2.3\n\n**Added**\n\n- Old.\n`

test('an **Added** in the Unreleased section: the next minor, else the next patch', () => {
  assert.equal(nextVersion('v1.2.3', LOG('**Added**\n\n- New.\n')), 'v1.3.0')
  assert.equal(nextVersion('v1.2.3', LOG('**Fixed**\n\n- A bug.\n')), 'v1.2.4')   // an older section's Added counts not
  assert.equal(nextVersion('v1.9.10', LOG('**Fixed**\n')), 'v1.9.11')
})

test('no Unreleased section on top: nothing to release; no tag yet: from v0.0.0', () => {
  assert.equal(nextVersion('v1.2.3', '# Changelog\n\n## v1.2.3\n\n**Added**\n'), '')
  assert.equal(nextVersion('v1.2.3', ''), '')
  assert.equal(nextVersion('', LOG('**Added**\n')), 'v0.1.0')
})

test('main fetched, the next version cut, said', () => {
  const w = shipKit()
  releaseCut(w)
  assert.deepEqual(w.steps, ['fetch', 'cut v1.3.0'])
  assert.deepEqual(w.said, ['  released v1.3.0'])
})

test('a release that fails names its log; one with nothing to release cuts nothing', () => {
  const w = shipKit()
  w.cuts = false
  releaseCut(w)
  assert.deepEqual(w.said, ['  release v1.3.0 failed (see /t/sessions/release-v1.3.0.log)'])
  const none = shipKit()
  none.changelog = '## v1.2.3\n'
  releaseCut(none)
  assert.deepEqual(none.steps, ['fetch'])
  assert.deepEqual(none.said,
    ['  nothing to release: CHANGELOG.md has no Unreleased section (it ships with the next release)'])
})
