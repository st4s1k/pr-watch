// The runners' session settings: a block each under the board's top, a plan line and a build line, each with the model
// and the effort dropdowns (/model's five rows with version and line; default, by size, low to max), the build line's workflows a button,
// a source radio per runner (subscription, API credit or Antigravity),
// "default" saying which; a pick shows at once and is written to state/sessions.json, the latest last; Watch says what
// a running session runs on.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData, Settings, Source } from '../hooks/model.ts'
import { DEFAULT } from '../hooks/settings.ts'
import { changed, inEffect, options, shown, type Lane, type Part } from '../hooks/settings.ts'
import { MODEL_ROWS } from '../hooks/models.ts'
import { RUNNING, WATCHED } from './fixtures.ts'
const BY_SIZE = 'by size (S medium, else high)'
const lane = (plan: [string, string], build: [string, string], workflows = false, source: Source = 'api') =>
  ({ plan: { model: plan[0], effort: plan[1] }, build: { model: build[0], effort: build[1] }, workflows, source })

test('the model list is /model\'s five in order, each with its version and line', () => {
  const rows = options('model', {}, 'default', 'Opus 5.5')
  expect(rows.map((o) => o.value)).toEqual(['default', 'opus', 'fable', 'sonnet', 'haiku'])
  expect(rows.map((o) => o.label)).toEqual(['Default (recommended)', 'Opus', 'Fable', 'Sonnet', 'Haiku'])
  expect(rows.map((o) => 'note' in o && o.note)).toEqual(MODEL_ROWS.map((r, i) => (i === 0 ? 'Opus 5.5' : r.version) + ' · ' + r.line))
  expect(rows[2]).toMatchObject({ note: 'Fable 5.1 · Most capable for your hardest and longest-running tasks', short: 'Fable 5.1' })
  expect(rows[0]).toMatchObject({ note: 'Opus 5.5 · Best for everyday, complex tasks', short: 'Default · Opus 5.5' })
  const read = options('model', { sonnet: { version: 'Sonnet 6' } }, 'sonnet', '')
  expect(read[3]).toMatchObject({ note: 'Sonnet 6 · Efficient for routine tasks', short: 'Sonnet 6' })   // a read wins
  expect(options('model', {}, 'default', 'Opus 5.5 1M')[0]).toMatchObject({ short: 'Default · Opus 5.5 1M' })
  const hand = options('model', {}, 'opus[1m]', '')
  expect(hand[0]).toEqual({ value: 'opus[1m]' })                                                   // a hand-set value shows as it is
  expect(hand.slice(1).map((o) => o.value)).toEqual(['default', 'opus', 'fable', 'sonnet', 'haiku'])
  expect(rows.map((o) => o.value)).not.toContain('best')
  expect(rows.map((o) => o.value)).not.toContain('opusplan')
})

test('the effort options: default, by size, low to max, the one set kept; a pick sets it', () => {
  expect(options('effort', {}, 'by-size', 'xhigh')).toEqual([{ value: 'default', label: 'default (xhigh)' },
    { value: 'by-size', label: BY_SIZE, short: 'by size: S medium, else high' }, { value: 'low' }, { value: 'medium' }, { value: 'high' }, { value: 'xhigh' }, { value: 'max' }])
  expect(options('effort', {}, 'gone', '').map((o) => o.value)[0]).toBe('gone')
  const s = DEFAULT
  expect(changed(s, 'plan.model', 'sonnet').plan).toEqual({ model: 'sonnet', effort: 'by-size' })
  expect(changed(s, 'plan.model', 'sonnet').build).toEqual(DEFAULT.build)                              // the other line stays
  expect(changed(s, 'build.effort', 'max').build).toEqual({ model: 'sonnet', effort: 'max' })
  expect(changed(s, 'build.model', 'opus').build.model).toBe('opus')
  expect(changed(s, 'plan.effort', 'low').plan.effort).toBe('low')
  expect(changed(s, 'workflows').workflows).toBe(true)
  expect(changed(s, 'source', 'antigravity')).toEqual({ ...s, source: 'antigravity' })                      // the source alone
  expect(changed(s, 'source', 'x')).toEqual(s)                                                       // not one of the sources: nothing
  expect([inEffect('api', false), inEffect('api', true), inEffect('subscription', false)])
    .toEqual(['subscription', 'api', 'subscription'])                                                // a pick counts while its master is on
  expect([inEffect('antigravity', false, false), inEffect('antigravity', false, true)]).toEqual(['subscription', 'antigravity'])
  expect(changed(s, 'source', 'cloud')).toEqual(s)                                                   // the cloud left the sources
})
