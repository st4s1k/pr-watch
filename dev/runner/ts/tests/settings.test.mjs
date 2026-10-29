// The runners' session settings as the settings tool says them (runner/ts/settingsline.ts): the stage and the size
// pick the line, "by size" resolved to medium for an S item and high for a larger one, "default" said only to a caller
// that passes none, a lane from before the split read in the new shape; --cloud alone. The read of
// each part: devboard/tests/reader-settings.test.ts. Made-up file contents only. Run by node's own test runner
// (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { resolved, settingsLine } from '../settingsline.ts'
import { settingsFrom } from '../../../devboard/hooks/reader/sessionsettings.ts'
import { setSetting } from '../settingwrite.mjs'
import { tempDir } from './tempdir.mjs'

test('the stage and the size pick the line; "default" effort is said only to a caller that passes none', () => {
  const none = undefined                                            // nothing written: build, size unknown
  assert.equal(settingsLine(['', '--says-default'], none), 'sonnet high off')
  assert.equal(settingsLine(['', '--stage', 'plan'], none), 'opus high off')
  assert.equal(settingsLine(['bugs', '--stage', 'build', '--size', 'S'], none), 'sonnet medium off')
  assert.equal(settingsLine(['bugs', '--stage', 'plan', '--size', 'S'], none), 'opus medium off')
  assert.equal(settingsLine(['', '--stage', 'build', '--size', 'XL'], none), 'sonnet high off')
  const tools = { tools: { plan: { model: 'opus', effort: 'xhigh' }, build: { model: 'default', effort: 'by-size' }, workflows: true } }
  assert.equal(settingsLine(['tools', '--stage', 'plan', '--size', 'S'], tools), 'opus xhigh on')   // a set effort stays
  assert.equal(settingsLine(['tools', '--stage', 'build', '--size', 'M', '--says-default'], tools), 'default high on')
  assert.equal(settingsLine(['', '--stage', 'build'], tools), 'sonnet high off')                   // another lane: its own
  const x = { '': { build: { model: 'x', effort: 'default' } } }
  assert.equal(settingsLine(['', '--says-default'], x), 'x default off')
  assert.equal(settingsLine([''], x), 'x xhigh off')                // a loop from before: claude takes no --effort default
})

test('a lane from before the split: its model for the build, effort by size; "default" there is Sonnet', () => {
  const old = { tools: { model: 'opus', effort: 'low', workflows: true }, bugs: { model: 'default', effort: 'max' } }
  assert.equal(settingsLine(['tools', '--stage', 'build', '--size', 'S'], old), 'opus medium on')
  assert.equal(settingsLine(['tools', '--stage', 'plan'], old), 'opus high on')
  assert.equal(settingsLine(['bugs', '--stage', 'build'], old), 'sonnet high off')
  assert.deepEqual([resolved('by-size', 'S'), resolved('by-size', 'M'), resolved('by-size', ''), resolved('low', 'S')],
    ['medium', 'high', 'high', 'low'])
})

test('the source is each runner\'s own: its pick, the subscription while its master switch is off', () => {
  const picks = { tools: { source: 'cloud' }, bugs: { source: 'api' }, testfix: { source: 'subscription' } }
  const src = (lane, masters) => settingsLine([lane, '--source'], picks, masters)
  const off = { api: false, cloud: false }
  const on = { api: true, cloud: true }
  assert.deepEqual(['bugs', 'tools', 'testfix'].map((l) => src(l, on)), ['api', 'cloud', 'subscription'])
  assert.deepEqual(['bugs', 'tools', 'testfix'].map((l) => src(l, off)), ['subscription', 'subscription', 'subscription'])
  assert.equal(src('bugs', { api: true, cloud: false }), 'api')
  assert.equal(src('tools', { api: true, cloud: false }), 'subscription')
})

test('--cloud says on only while the runner picked cloud and the cloud master is on', () => {
  const picks = { tools: { source: 'cloud' }, bugs: { source: 'api' } }
  assert.equal(settingsLine(['tools', '--cloud'], undefined), 'off')
  assert.equal(settingsLine(['tools', '--cloud'], picks, { api: true, cloud: false }), 'off')
  assert.deepEqual(['tools', 'bugs', ''].map((l) => settingsLine([l, '--cloud'], picks, { api: true, cloud: true })), ['on', 'off', 'off'])
})

test('a lane from before the sources: cloud true reads as cloud, anything else as the API credit', () => {
  const old = { tools: { cloud: true }, bugs: { cloud: 'yes' }, testfix: { cloud: false } }
  const on = { api: true, cloud: true }
  assert.deepEqual(['tools', 'bugs', 'testfix', ''].map((l) => settingsLine([l, '--source'], old, on)), ['cloud', 'api', 'api', 'api'])
})

test('sessions.json is read by the id or the old key; written by the old key until the ids are taken, then by the id', (t) => {
  const old = { testfix: { build: { model: 'x', effort: 'low' } } }
  assert.equal(settingsFrom(old).testfix.build.model, 'x')
  assert.equal(settingsFrom({ tests: old.testfix }).testfix.build.model, 'x')
  const dir = tempDir(t, 'settings')
  mkdirSync(join(dir, 'state'))
  const file = join(dir, 'state', 'sessions.json')
  const keys = () => Object.keys(JSON.parse(readFileSync(file, 'utf8')))
  writeFileSync(file, JSON.stringify(old))
  setSetting(dir, 'testfix', 'workflows', 'true')
  assert.deepEqual(keys(), ['', 'bugs', 'testfix', 'tools', 'rust'])   // no state/.lane-ids: the runners on old code read these
  writeFileSync(join(dir, 'state', '.lane-ids'), 'x\n')
  setSetting(dir, 'testfix', 'workflows', 'false')
  assert.deepEqual(keys(), ['app', 'bugs', 'tests', 'tools', 'rust'])
})
