// What node keeps of a release (runner/ts/release.ts) on a made-up world: the next version, minor with an **Added** in the
// Unreleased section, else patch, nothing without that section on top; whether main has a release to cut. The cut itself is
// Rust's (board-window/tests/release.rs). Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { appUnreleased, nextVersion } from '../release.ts'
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
})

test('no Unreleased section on top: nothing to release; no tag yet: from v0.0.0', () => {
  assert.equal(nextVersion('v1.2.3', '# Changelog\n\n## v1.2.3\n\n**Added**\n'), '')
  assert.equal(nextVersion('v1.2.3', ''), '')
  assert.equal(nextVersion('', LOG('**Added**\n')), 'v0.1.0')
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
