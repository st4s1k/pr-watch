// A VIP waits for its needs and lifts them (vipneeds.ts, waitsworld.mjs's vipWorld), in made-up folders: a chain A needs
// B needs C with A marked builds C, B, A; a need in another lane is lifted in that lane; unmarking drops them back.
//   node --test runner/ts/tests/vipneeds.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { filesIn } from '../item.mjs'
import { vipWorld } from '../waitsworld.mjs'
import { vipFile } from '../vip.ts'
import { unmet } from '../../../devboard/hooks/reader/needwait.ts'
import { lifted } from '../vipneeds.ts'

const put = (t, folder, id, needs = []) => {       // a queued pair: its JSON and its prose
  mkdirSync(join(t, 'queue', folder), { recursive: true })
  mkdirSync(join(t, 'queue', 'items'), { recursive: true })
  writeFileSync(join(t, 'queue', 'items', `${id}.md`), `Do: ${id}.\n${needs.map((n) => `Needs: item ${n} done\n`).join('')}`)
  writeFileSync(join(t, 'queue', folder, `${id}.json`), JSON.stringify({ id, title: `Item ${id}.`, size: 'S', kind: 'feature',
    lane: folder, content: [`items/${id}.md`], queued: '2026-11-03 10:00' }))
}
const world = () => {
  const t = mkdtempSync(join(tmpdir(), 'vipneeds-'))
  mkdirSync(join(t, 'state'), { recursive: true })
  return { t, s: join(t, 'state') }
}
const mark = (f, lane, item) => writeFileSync(join(f.s, vipFile(lane, false)),
  JSON.stringify([{ item, title: `Item ${item}`, who: 'you', at: '' }]))
const queued = (f, folder) => () => filesIn(join(f.t, 'queue'), join(f.t, 'queue', folder))
const pick = (f, lane, folder) => vipWorld({ ...f, pauses: lane }, queued(f, folder), () => false).vipItem()?.item ?? null

test('lifted: needs come first, deepest first; done and unknown needs are passed over', () => {
  const texts = new Map([['a', 'Needs: item b done\n'], ['b', 'Needs: item c done\nNeeds: item x done\n'], ['c', '']])
  assert.deepEqual(lifted(['a'], texts, new Set()), ['c', 'b', 'a'])
  assert.deepEqual(lifted(['a'], texts, new Set(['c'])), ['b', 'a'])
})

test('a chain of three builds C, then B, then A; unmarking drops them back', () => {
  const f = world()
  try {
    put(f.t, 'app', 'a', ['b']); put(f.t, 'app', 'b', ['c']); put(f.t, 'app', 'c')
    mark(f, 'queue', 'a')
    assert.equal(pick(f, 'queue', 'app'), 'c')
    mkdirSync(join(f.t, 'queue', 'done', 'app'), { recursive: true })
    writeFileSync(join(f.t, 'queue', 'done', 'app', 'c.json'), '{}')
    assert.equal(pick(f, 'queue', 'app'), 'b')
    rmSync(join(f.s, vipFile('queue', false)))
    assert.equal(pick(f, 'queue', 'app'), null)
  } finally { rmSync(f.t, { recursive: true, force: true }) }
})

test('a need in another lane is lifted in that lane, and the VIP waits in its own', () => {
  const f = world()
  try {
    put(f.t, 'app', 'a', ['d']); put(f.t, 'tools', 'd')
    mark(f, 'queue', 'a')
    assert.equal(pick(f, 'queue', 'app'), null)      // a's need d is not done: a is not offered
    assert.equal(pick(f, 'tools', 'tools'), 'd')          // the tools lane builds d as a VIP
  } finally { rmSync(f.t, { recursive: true, force: true }) }
})

test('the shared need cases', () => {
  const cases = JSON.parse(readFileSync(new URL('./fixtures/needs-on-parts.json', import.meta.url), 'utf8'))
  for (const c of cases.unmet) {
    const text = c.needs.map((n) => `Needs: item ${n} done`).join('\n')
    assert.deepEqual(unmet(text, new Set(c.done), new Map(Object.entries(c.texts))), c.unmet, c.name)
  }
  for (const c of cases.lifted) {
    assert.deepEqual(lifted(c.marked, new Map(Object.entries(c.texts)), new Set(c.done)), c.lifted, c.name)
  }
})
