// The daily groom's questions, only while their item is still queued or parked (dev/queue/<lane>/ and parked/<lane>/):
// an ask whose item the maintainer dropped by hand is not shown, one whose item is still there is, tagged right after
// its title or not. Nothing real is read: a made-up world (world.ts).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { stillAsked } from '../hooks/reader/asks.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { read } from '../hooks/reader/progress.ts'
import { queue } from '../hooks/reader/queue.ts'
import { text } from '../hooks/reader/words.ts'
import { fakeIo, STATE, TOOLS } from './world.ts'

const Q = TOOLS + '/queue/'
const ITEMS = {                                         // what is queued or parked
  [Q + 'app/a-feature.item']: '**A feature.** *(M · feature)* Text.\n',
  [Q + 'bugs/a-bug-on-main.item']: '**A bug on main.** *(S · bug)* Text.\n',
  [Q + 'bugs/told-in-full.item']: '**A bug told in full first.** Its story, then its tag. *(S · bug)*\n',
  [Q + 'tools/a-tools-item.item']: '**A tools item.** *(S · bug)* Text.\n',
  [Q + 'parked/app/a-parked-one.item']: '**A parked one.** Why.\nParked: 2026-10-25 10:00 · why\n',
  [Q + 'parked/tools/a-parked-tools-item.item']: '**A parked tools item.** Why.\nParked: 2026-10-25 10:00 · why\n',
}
const ask = (list: string, title: string) => ({ list, title, why: 'shipped?' })
const groomed = (...asks: ReturnType<typeof ask>[]) => JSON.stringify({ at: '2026-10-07T03:10:00', dropped: [ask('queue', 'Gone')], asks })
const titles = (g: { asks: { title: string }[] } | null | undefined) => g?.asks.map((a) => a.title)

// The case seen on 2026-10-07: bugs asked about, one then dropped by hand (its file gone)
const world = (groom: string) => fakeIo({ files: { [STATE + '/groom.json']: groom, ...ITEMS,
  [Q + 'bugs/in-the-queue.item']: '**In the queue.** Its story first. *(S · bug)*\n' } })

test('an ask whose item was dropped by hand is not shown; one whose item is still queued or parked is', async () => {
  const { data } = await read(world(groomed(ask('bugs', 'Dropped by hand'), ask('bugs', 'In the queue'), ask('bugs', 'A bug on'),
    ask('bugs', 'A bug told in full first'), ask('queue', 'A feature'), ask('waiting', 'A parked one'),
    ask('tools', 'A tools item'), ask('tools', 'A parked tools item'), ask('queue', 'Shipped long ago'))), { json: false, peek: true })
  expect(titles(data.queue?.groom)).toEqual(['In the queue', 'A bug on', 'A bug told in full first', 'A feature', 'A parked one',
    'A tools item', 'A parked tools item'])
  const said = text(data, 'today').join('\n')    // /progress's lines
  expect(said).toMatch(/\n  1\. Drop bug "In the queue"\? Shipped\?\n/)
  expect(said).not.toMatch(/Dropped by hand/)
})

test('the item a runner builds keeps its ask, though its build took it out of the list', async () => {
  const io = world(groomed(ask('queue', 'Being built'), ask('queue', 'Dropped by hand')))
  expect(titles((await queue(io, filesOf(io), 'Being built.', null)).groom)).toEqual(['Being built'])
})

test('with no ask left, the groom still says what it dropped and when, and /progress asks nothing of it', async () => {
  const { data } = await read(world(groomed(ask('bugs', 'Dropped by hand'))), { json: false, peek: true })
  expect([data.queue?.groom?.asks, data.queue?.groom?.dropped]).toEqual([[], 1])
  expect(text(data, 'today').join('\n')).not.toMatch(/Drop /)
})

test('an ask matches its item by full title or title start, with or without the closing dot; an empty one matches none', () => {
  const groom = { when: 'Mon 03:10', dropped: 2, asks: [ask('queue', 'A bug.'), ask('queue', 'A b'), ask('queue', ''), ask('queue', 'A bugs')] }
  expect(stillAsked(groom, ['A bug.'])).toEqual({ ...groom, asks: [ask('queue', 'A bug.'), ask('queue', 'A b')] })
  expect(stillAsked(null, ['A bug'])).toBeNull()
})
