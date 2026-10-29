// What each lane's Parked part lists (reader/lanepark.ts): every lane's files in dev/queue/parked/<lane>/ (a park with
// its time and why, a cut item with "cut: <why>"), newest first; an item already back in a queue left out. WORK.md and
// work.md are never read. Nothing real is read.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { lanePark, laneLater } from '../hooks/reader/lanepark.ts'
import { fakeIo, TOOLS } from './world.ts'

const park = (title: string, at: string, why: string) => `**${title}** *(S · bug)* Words.\nParked: 2026-10-${at} · ${why}\n`
const world = (files: Record<string, string> = {}) => {
  const io = fakeIo({ files })
  return { io, f: filesOf(io) }
}

test("the tools' parked files come first in time order with their why and file", async () => {
  const { io, f } = world({ [TOOLS + '/queue/parked/tools/one.item']: park('One.', '24 09:12', 'check failed twice'),
    [TOOLS + '/queue/parked/tools/two.item']: park('Two.', '25 08:00', 'parked by you') })
  const rows = await lanePark(io, f, [])
  expect(rows.tools).toEqual([
    { title: 'Two', day: '10-25 08:00', why: 'parked by you', file: TOOLS + '/queue/parked/tools/two.item' },
    { title: 'One', day: '10-24 09:12', why: 'check failed twice', file: TOOLS + '/queue/parked/tools/one.item' }])
})

test('an app item whose title is in a queue again (an Unpark half applied) is left out', async () => {
  const { io, f } = world({ [TOOLS + '/queue/parked/bugs/a.item']: park('A bug item.', '22 16:05', 'parked by you') })
  expect((await lanePark(io, f, ['A bug item.'])).bugs).toEqual([])
  expect((await lanePark(io, f, [])).bugs!.map((r) => r.title)).toEqual(['A bug item'])
})

test("a file in parked/bugs lands in Bugs, one in parked/tests in the tests' lane, one in parked/app in Features, each with its why and file", async () => {
  const cut = (title: string) => park(title, '24 09:12', 'cut: not now')
  const files = { [TOOLS + '/queue/parked/bugs/a.item']: cut('A cut bug.'), [TOOLS + '/queue/parked/tests/b.item']: cut('A cut test.'),
    [TOOLS + '/queue/parked/app/c.item']: cut('A cut feature.') }
  const { io, f } = world(files)
  const rows = await lanePark(io, f, ['A cut feature.'])
  expect(rows.bugs).toEqual([{ title: 'A cut bug', day: '10-24 09:12', why: 'cut: not now', file: TOOLS + '/queue/parked/bugs/a.item' }])
  expect(rows.testfix).toEqual([{ title: 'A cut test', day: '10-24 09:12', why: 'cut: not now', file: TOOLS + '/queue/parked/tests/b.item' }])
  expect(rows.queue).toEqual([])                    // its title is queued again: a half-done Unpark
  expect((await lanePark(io, f, [])).queue!.map((r) => r.title)).toEqual(['A cut feature'])
})

test('WORK.md and work.md are never read for the Parked part', async () => {
  const { io, f } = world({ [TOOLS + '/work.md']: '- **In a list.** Parked by the tools runner on 2026-10-20 09:12: x. Its branch: y.\n' })
  expect(await lanePark(io, f, [])).toEqual({ queue: [], bugs: [], testfix: [], tools: [], rust: [] })
  expect(io.seen.filter((p) => /work\.md$/i.test(p))).toEqual([])
})

test('a parked pair is listed like a parked file', async () => {
  const json = { id: 'x', title: 'A pair.', size: 'S', kind: 'bug', lane: 'tools', content: ['items/x.md'],
    parked: { at: '2026-10-24 09:12', why: 'check failed twice' } }
  const { io, f } = world({ [TOOLS + '/queue/parked/tools/x.json']: JSON.stringify(json), [TOOLS + '/queue/items/x.md']: 'Words.\n' })
  expect((await lanePark(io, f, [])).tools).toEqual([
    { title: 'A pair', day: '10-24 09:12', why: 'check failed twice', file: TOOLS + '/queue/parked/tools/x.json', md: 'Words.\n' }])
})

test('a parked and a later row carry their md', async () => {
  const pair = (id: string, more: object) => JSON.stringify({ id, title: id + ' pair.', size: 'S', kind: 'bug', lane: 'tools', content: [`items/${id}.md`], ...more })
  const { io, f } = world({ [TOOLS + '/queue/parked/tools/p.json']: pair('p', { parked: { at: '2026-10-24 09:12', why: 'x' } }),
    [TOOLS + '/queue/items/p.md']: 'Parked words.\n', [TOOLS + '/queue/later/tools/l.json']: pair('l', { queued: '2026-10-20 08:00' }),
    [TOOLS + '/queue/items/l.md']: 'Later words.\n' })
  expect((await lanePark(io, f, [])).tools![0]!.md).toBe('Parked words.\n')
  expect((await laneLater(io, f)).tools![0]!.md).toBe('Later words.\n')
})

test("a parked row shows what it waits for, or that a wait can't be checked", async () => {
  const waits = (...w: string[]) => w.map((x) => `Waits: ${x}\n`).join('')
  const file = (n: string) => TOOLS + `/queue/parked/tools/${n}.item`
  const { io, f } = world({ [file('a')]: park('A.', '24 09:12', 'x').replace('Parked:', waits('maintenance mode') + 'Parked:'),
    [file('b')]: park('B.', '23 09:12', 'y').replace('Parked:', waits('when it rains') + 'Parked:') })
  expect((await lanePark(io, f, [])).tools!.map((r) => r.why)).toEqual(['x · waits: maintenance mode', "y · can't check 'when it rains'"])
})
