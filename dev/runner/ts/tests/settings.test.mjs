// The runners' session settings as the settings tool says them (runner/ts/settingsline.ts): the stage and the size
// pick the line, "by size" resolved from the Plan or Build row of the By size table, "default" said only to a caller
// that passes none, a lane from before the split read in the new shape. The read of
// each part: devboard/tests/reader-settings.test.ts. Made-up file contents only. Run by node's own test runner
// (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { resolved, settingsLine } from '../settingsline.ts'
import { backAt } from '../../../devboard/hooks/reader/clock.ts'
import { BY_SIZE, settingsFrom } from '../../../devboard/hooks/reader/sessionsettings.ts'
import { setBySize, setSetting } from '../settingwrite.mjs'
import { tempDir } from './tempdir.mjs'

test('the stage and the size pick the line; "default" effort is said only to a caller that passes none', () => {
  const none = undefined                                            // nothing written: build, size unknown
  assert.equal(settingsLine(['', '--says-default'], none), 'sonnet medium off')
  assert.equal(settingsLine(['', '--stage', 'plan'], none), 'opus high off')
  assert.equal(settingsLine(['bugs', '--stage', 'build', '--size', 'S'], none), 'sonnet medium off')
  assert.equal(settingsLine(['bugs', '--stage', 'plan', '--size', 'S'], none), 'opus medium off')
  assert.equal(settingsLine(['', '--stage', 'build', '--size', 'XL'], none), 'sonnet xhigh off')
  const tools = { tools: { plan: { model: 'opus', effort: 'xhigh' }, build: { model: 'default', effort: 'by-size' }, workflows: true } }
  assert.equal(settingsLine(['tools', '--stage', 'plan', '--size', 'S'], tools), 'opus xhigh on')   // a set effort stays
  assert.equal(settingsLine(['tools', '--stage', 'build', '--size', 'M', '--says-default'], tools), 'default medium on')
  assert.equal(settingsLine(['', '--stage', 'build'], tools), 'sonnet medium off')                   // another lane: its own
  const x = { '': { build: { model: 'x', effort: 'default' } } }
  assert.equal(settingsLine(['', '--says-default'], x), 'x default off')
  assert.equal(settingsLine([''], x), 'x xhigh off')                // a loop from before: claude takes no --effort default
})

test('a lane from before the split: its model for the build, effort by size; "default" there is Sonnet', () => {
  const old = { tools: { model: 'opus', effort: 'low', workflows: true }, bugs: { model: 'default', effort: 'max' } }
  assert.equal(settingsLine(['tools', '--stage', 'build', '--size', 'S'], old), 'opus medium on')
  assert.equal(settingsLine(['tools', '--stage', 'plan'], old), 'opus high on')
  assert.equal(settingsLine(['bugs', '--stage', 'build'], old), 'sonnet medium off')
  assert.deepEqual([resolved('by-size', 'S'), resolved('by-size', 'M'), resolved('by-size', ''), resolved('low', 'S')],
    ['medium', 'medium', 'medium', 'low'])
})

test('the source is each runner\'s own: its pick, the subscription while its master switch is off', () => {
  const picks = { tools: { source: 'antigravity' }, bugs: { source: 'api' }, testfix: { source: 'subscription' } }
  const src = (lane, masters) => settingsLine([lane, '--source'], picks, masters)
  const off = { api: false, agy: false }
  const on = { api: true, agy: true }
  assert.deepEqual(['bugs', 'tools', 'testfix'].map((l) => src(l, on)), ['api', 'antigravity', 'subscription'])
  assert.deepEqual(['bugs', 'tools', 'testfix'].map((l) => src(l, off)), ['subscription', 'subscription', 'subscription'])
  assert.equal(src('bugs', { api: true, agy: false }), 'api')
  assert.equal(src('tools', { api: true, agy: false }), 'subscription')
})

test('the cloud left the sources: a stored cloud, or the old cloud true, reads as the subscription', () => {
  const on = { api: true, agy: true }
  const stored = { tools: { source: 'cloud' }, bugs: { source: 'api' } }
  assert.deepEqual(['tools', 'bugs'].map((l) => settingsLine([l, '--source'], stored, on)), ['subscription', 'api'])
  const old = { tools: { cloud: true }, bugs: { cloud: 'yes' }, testfix: { cloud: false } }
  assert.deepEqual(['tools', 'bugs', 'testfix', ''].map((l) => settingsLine([l, '--source'], old, on)),
    ['subscription', 'api', 'api', 'api'])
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
  assert.deepEqual(keys(), ['', 'bugs', 'testfix', 'tools', 'refactor'])   // no state/.lane-ids: the runners on old code read these
  writeFileSync(join(dir, 'state', '.lane-ids'), 'x\n')
  setSetting(dir, 'testfix', 'workflows', 'false')
  assert.deepEqual(keys(), ['app', 'bugs', 'tests', 'tools', 'refactor'])
})

test('by size reads the saved rows: a Plan row and a Build row, an old flat map is the Plan row, a bad cell its default', () => {
  const by = (bySize) => ({ tools: { plan: { model: 'opus', effort: 'by-size' }, build: { model: 'sonnet', effort: 'by-size' } }, bySize })
  const line = (stage, size, bySize) => settingsLine(['tools', '--stage', stage, ...(size ? ['--size', size] : [])], by(bySize))
  assert.equal(line('plan', 'XL'), 'opus max off')                      // no bySize: the defaults
  assert.equal(line('build', 'XL'), 'sonnet xhigh off')
  assert.equal(line('plan', 'XL', { XL: 'high' }), 'opus high off')     // an old flat map: the Plan row
  assert.equal(line('build', 'XL', { XL: 'high' }), 'sonnet xhigh off')
  assert.equal(line('build', 'S', { build: { S: 'x' } }), 'sonnet medium off')   // a bad cell: its default
  assert.equal(line('build', 'L', { build: { L: 'max' } }), 'sonnet max off')
  assert.equal(line('plan', 'L', { build: { L: 'max' } }), 'opus xhigh off')     // the other row as it is
  assert.equal(line('plan', ''), 'opus high off')                       // no size said: M's
  assert.equal(line('build', ''), 'sonnet medium off')
  assert.equal(resolved('by-size', 'S', { ...BY_SIZE.build, S: 'low' }), 'low')
})

test('set-setting by-size writes both rows and keeps the lanes', (t) => {
  const dir = tempDir(t, 'settings')
  mkdirSync(join(dir, 'state'))
  const file = join(dir, 'state', 'sessions.json')
  const read = () => JSON.parse(readFileSync(file, 'utf8'))
  writeFileSync(file, JSON.stringify({ tools: { workflows: true }, keepLogsDays: 30 }))
  setBySize(dir, 'build', 'XL', 'max')
  assert.deepEqual(read().bySize, { plan: BY_SIZE.plan, build: { ...BY_SIZE.build, XL: 'max' } })
  assert.equal(read().keepLogsDays, 30)
  assert.equal(read().tools.workflows, true)
  setSetting(dir, 'tools', 'workflows', 'false')                    // a later setting keeps the rows
  assert.equal(read().bySize.build.XL, 'max')
  writeFileSync(file, JSON.stringify({ bySize: { S: 'low' } }))     // an old flat map: the Plan row
  setBySize(dir, 'build', 'M', 'high')
  assert.equal(read().bySize.plan.S, 'low')
  assert.equal(read().bySize.build.M, 'high')
})

test('backAt: "at 18:41" today, "Fri 6 Nov 18:41" on another day', () => {
  const now = new Date(2026, 9, 31, 23, 50)
  assert.equal(backAt(new Date(2026, 9, 31, 18, 41), now), 'at 18:41')
  assert.equal(backAt(new Date(2026, 10, 6, 18, 41), now), 'Fri 6 Nov 18:41')
  assert.equal(backAt(new Date(2026, 10, 1, 0, 10), now), 'Sun 1 Nov 00:10')
})

test('a job reads its own key by its label', () => {
  const json = { groom: { model: 'sonnet', effort: 'low', source: 'subscription' },
    docsweep: { model: 'opus', effort: 'by-size', source: 'antigravity' } }
  const on = { api: true, agy: true }
  assert.equal(settingsLine(['--job', 'groom'], json, on), 'sonnet low off')
  assert.equal(settingsLine(['--job', 'groom', '--source'], json, on), 'subscription')
  assert.equal(settingsLine(['--job', 'docsweep'], json, on), 'opus medium off') // by-size is not a job effort: M's cell of Build
  assert.equal(settingsLine(['--job', 'docsweep', '--source'], json, on), 'antigravity')
  assert.equal(settingsLine(['--job', 'docsweep', '--source'], json, { api: true, agy: false }), 'subscription')
})

test('a job with no key runs as before', () => {
  const on = { api: true, agy: true }
  assert.equal(settingsLine(['--job', 'doctor'], undefined, on), 'opus high off')
  assert.equal(settingsLine(['--job', 'docsweep'], undefined, on), 'sonnet medium off')
  assert.equal(settingsLine(['--job', 'doctor', '--source'], undefined, on), 'api')
  const app = { '': { plan: { model: 'haiku', effort: 'by-size' }, build: { model: 'opus', effort: 'low' }, source: 'antigravity' },
    bySize: { plan: { M: 'max' } } }
  assert.equal(settingsLine(['--job', 'doctor'], app, on), 'haiku max off')
  assert.equal(settingsLine(['--job', 'docsweep'], app, on), 'opus low off')
  assert.equal(settingsLine(['--job', 'triage', '--source'], app, on), 'antigravity')
})
