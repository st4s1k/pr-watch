// The queue as a folder of item files (reader/queuefolder.ts): the board and /progress read dev/queue/<lane>/ in
// the groom's order, each lane from its own folder; WORK.md and work.md are never listed.
// A made-up world (world.ts); nothing real is read.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { queue } from '../hooks/reader/queue.ts'
import { folderFiles, itemTag } from '../hooks/reader/queuefolder.ts'
import { tools } from '../hooks/reader/tools.ts'
import { fakeIo, STATE, TOOLS } from './world.ts'

const file = (lane: string, name: string, title: string, tag: string, more = '') =>
  [TOOLS + '/queue/' + lane + '/' + name + '.item', `**${title}.** *(${tag})* Text.\n${more}\n`] as const
const titles = (items: { title: string }[]) => items.map((i) => i.title)
const WORK = '# Work\n\n## Queue (in order)\n\n1. **From the list.** *(S · bug)* Text.\n\n## Bugs (in order)\n\n## Done\n'
const LISTS = { [TOOLS + '/work.md']: WORK, [TOOLS + '/WORK.md']: WORK, [TOOLS + '/tests-work.md']: WORK, [TOOLS + '/../WORK.md']: WORK }

const MIXED = Object.fromEntries([
  ...[1, 2, 3, 4].map((n) => file('app', 's' + n, 'S' + n, 'S · feature')),
  ...[1, 2, 3].map((n) => file('app', 'm' + n, 'M' + n, 'M · feature')),
  file('app', 'l1', 'L1', 'L · feature'),
  file('app', 'l-old', 'L old', 'L · feature', 'Queued: 2026-10-04 11:00'),            // 73 hours before the world's now
  file('app', 'pin', 'Pinned one', 'M · feature', 'Pinned: first.'),
])

test('the app lane reads its folder: the pinned one first, the 3-day one next, then the turns over size', async () => {
  const io = fakeIo({ files: MIXED })
  const q = await queue(io, filesOf(io), null, null)
  expect(titles(q.next)).toEqual(['Pinned one', 'L old', 'S1', 'S2', 'S3', 'M1', 'M2', 'L1', 'S4', 'M3'])
  expect(q.next.map((i) => i.n)).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10])
  expect(q.count).toBe(10)
})

test('a lane reads only its folder: WORK.md and work.md in the world are never listed', async () => {
  const inbox = { [TOOLS + '/inbox/01-from-inbox.item']: '**From the inbox.** *(M · bug)* New.\n' }
  const io = fakeIo({ files: { ...inbox, ...LISTS, [TOOLS + '/queue/app/.keep']: '', [TOOLS + '/queue/app/notes.txt']: 'x' } })
  const q = await queue(io, filesOf(io), null, null)
  expect([q.next, q.bugs, q.testfix].map(titles)).toEqual([[], [], []])
  expect(io.seen.filter((p) => /work\.md$/i.test(p))).toEqual([])                  // no list read, in a file or from git
  expect(io.ran.filter((argv) => argv.some((a) => /(WORK|work)\.md$/.test(a)))).toEqual([])
})

test("each lane has its own folder: a bugs file shows in the bugs, a tests file in the tests runner's list, neither in the app lane", async () => {
  const io = fakeIo({ files: Object.fromEntries([file('bugs', 'b1', 'A bug', 'S · bug'), file('tests', 't1', 'A test', 'M · bug')]) })
  const q = await queue(io, filesOf(io), null, null)
  expect(titles(q.bugs)).toEqual(['A bug'])
  expect(titles(q.testfix)).toEqual(['A test'])
  expect(titles(q.next)).toEqual([])
})

test('a new file shows at its place on the next read, a deleted one is gone', async () => {
  const io = fakeIo({ files: Object.fromEntries([file('app', 'a', 'First', 'S · bug'), file('app', 'b', 'Third', 'L · bug')]) })
  const read = async () => titles((await queue(io, filesOf(io), null, null)).next)
  expect(await read()).toEqual(['First', 'Third'])
  const [path, text] = file('app', 'c', 'Second', 'M · bug')
  io.files[path] = text
  expect(await read()).toEqual(['First', 'Second', 'Third'])
  delete io.files[TOOLS + '/queue/app/a.item']
  expect(await read()).toEqual(['Second', 'Third'])
})

test('the item being built is first, marked and not listed twice', async () => {
  const io = fakeIo({ files: MIXED })
  const q = await queue(io, filesOf(io), 'S2.', null)
  expect(q.next[0]).toMatchObject({ title: 'S2', size: 'S', kind: 'feature', building: true, n: 1 })
  expect(titles(q.next).filter((t) => t === 'S2')).toHaveLength(1)
  expect(q.next.filter((i) => i.building)).toHaveLength(1)
})

test("state/queue-turns.json says where each lane's turns start", async () => {
  const files = Object.fromEntries([file('app', 's1', 'S1', 'S · bug'), file('app', 'm1', 'M1', 'M · bug'), file('app', 'l1', 'L1', 'L · bug')])
  const io = fakeIo({ files: { ...files, [STATE + '/queue-turns.json']: JSON.stringify({ queue: 3 }) } })
  expect(titles((await queue(io, filesOf(io), null, null)).next)).toEqual(['M1', 'L1', 'S1'])
})

test("the tools' queue reads dev/queue/tools/ and ignores work.md", async () => {
  const work = '# Tools\n\n## Queue (in order)\n\n1. **From work.md.** *(S · bug)* Text.\n\n## Waiting for the maintainer\n\n## Done\n'
  const files = Object.fromEntries([file('tools', 'a', 'Big one', 'L · feature'), file('tools', 'b', 'Small one', 'S · bug', 'Spec: specs/small.md')])
  const specs = { [TOOLS + '/specs/small.md']: '# small' }
  const io = fakeIo({ files: { ...files, ...specs, [TOOLS + '/work.md']: work } })
  const q = (await tools(io, filesOf(io), [], [])).queue
  expect(q.next.map((i) => [i.n, i.title, i.spec])).toEqual([[1, 'Small one', TOOLS + '/specs/small.md'], [2, 'Big one', undefined]])
  expect(q.count).toBe(2)
  const none = fakeIo({ files: { [TOOLS + '/work.md']: work } })
  expect(titles((await tools(none, filesOf(none), [], [])).queue.next)).toEqual([])
})

test("the building item's tag is read from its file, which may be in done/<lane>/ already", async () => {
  const [path, text] = file('app', 'x', 'Built one', 'M · behaviour')
  const done = { [path.replace('/queue/app/', '/queue/done/app/')]: text }
  const io = fakeIo({ files: done })
  expect((await queue(io, filesOf(io), 'Built one.', null)).next[0]).toMatchObject({ title: 'Built one', size: 'M', kind: 'behaviour', building: true })
})

test('folderItems lists a pair in order: a pinned pair goes before an .item without Pinned', async () => {
  const json = { id: 'p', title: 'Pair one.', size: 'S', kind: 'feature', lane: 'app', content: ['items/p.md'], pinned: true }
  const io = fakeIo({ files: Object.fromEntries([file('app', 'a', 'Plain one', 'S · feature'),
    [TOOLS + '/queue/app/p.json', JSON.stringify(json)], [TOOLS + '/queue/items/p.md', 'Words.\n']]) })
  const q = await queue(io, filesOf(io), null, null)
  expect(titles(q.next)).toEqual(['Pair one', 'Plain one'])
  expect(q.next.map((i) => [i.size, i.kind])).toEqual([['S', 'feature'], ['S', 'feature']])
})

test('each queued item carries its own text as md', async () => {
  const json = { id: 'p', title: 'Pair one.', size: 'S', kind: 'feature', lane: 'app', content: ['items/p.md'] }
  const io = fakeIo({ files: Object.fromEntries([file('app', 'a', 'Plain one', 'S · feature'),
    [TOOLS + '/queue/app/p.json', JSON.stringify(json)], [TOOLS + '/queue/items/p.md', '## Heading\n\n- one\n']]) })
  const q = await queue(io, filesOf(io), null, null)
  expect(q.next.map((i) => [i.title, i.md])).toEqual([['Plain one', undefined], ['Pair one', '## Heading\n\n- one\n']])
})

test('a pair with a fault is skipped; folderText finds a pair in done/', async () => {
  const done = { id: 'd', title: 'Done pair.', size: 'M', kind: 'bug', lane: 'app', content: ['items/d.md'], done: { sha: 'abc1234' } }
  const io = fakeIo({ files: { [TOOLS + '/queue/app/bad.json']: '{"id":"bad"}', [TOOLS + '/queue/done/app/d.json']: JSON.stringify(done),
    [TOOLS + '/queue/items/d.md']: 'Words.\n' } })
  const f = filesOf(io)
  expect(await folderFiles(io, f, 'app')).toEqual([])
  expect(await itemTag(io, f, 'Done pair')).toEqual({ size: 'M', kind: 'bug' })
})

const pair = (lane: string, id: string, title: string, more: object = {}, where = '') =>
  [[TOOLS + '/queue/' + where + lane + '/' + id + '.json', JSON.stringify({ id, title, size: 'S', kind: 'feature', lane, content: [`items/${id}.md`], ...more })],
    [TOOLS + '/queue/items/' + id + '.md', 'Words.\n']] as const
const world = (...pairs: (readonly (readonly [string, string])[])[]) => fakeIo({ files: Object.fromEntries(pairs.flat()) })

test('an item whose need is queued in another lane says "waits for <its title>"', async () => {
  const io = world(pair('app', 'b', 'Second one.', { needs: ['a'] }), pair('bugs', 'a', 'First one.'))
  const q = await queue(io, filesOf(io), null, null)
  expect(q.next.map((i) => [i.title, i.waits])).toEqual([['Second one', 'waits for First one.']])
})

test('a queue item has its id, and the ids of its unmet needs for the devboard', async () => {
  const io = world(pair('app', 'b', 'Second one.', { needs: ['a'] }), pair('bugs', 'a', 'First one.'))
  const q = await queue(io, filesOf(io), null, null)
  expect(q.next.map((i) => [i.id, i.after])).toEqual([['b', ['a']]])
})

test('a need in later/ or in no folder says "waits for <name>: not in the queue"', async () => {
  const io = world(pair('app', 'b', 'Second one.', { needs: ['a', 'nowhere'] }), pair('bugs', 'a', 'Parked later.', {}, 'later/'))
  const q = await queue(io, filesOf(io), null, null)
  expect(q.next[0]!.waits).toBe('waits for Parked later.: not in the queue · nowhere: not in the queue')
})

test("an item with needs is in its lane's queue list, never under Parked", async () => {
  const io = world(pair('app', 'b', 'Second one.', { needs: ['a'] }), pair('bugs', 'a', 'First one.'))
  const q = await queue(io, filesOf(io), null, null)
  expect(titles(q.next)).toEqual(['Second one'])
  expect(io.seen.filter((p) => p.includes('/parked/app/b'))).toEqual([])
})

test('a need in done/ leaves no waits words, and a lane with no needs reads no other folder', async () => {
  const io = world(pair('app', 'b', 'Second one.', { needs: ['a'] }), pair('tools', 'a', 'First one.', { done: { sha: 'abc1234' } }, 'done/'))
  const q = await queue(io, filesOf(io), null, null)
  expect(q.next[0]).not.toHaveProperty('waits')
  const plain = world(pair('app', 'c', 'Plain one.'))
  await queue(plain, filesOf(plain), null, null)
  expect(plain.seen.filter((p) => p.includes('/later/'))).toEqual([])
})

test('an id in done/ and again queued counts as done: the board agrees with the runners', async () => {
  const io = world(pair('app', 'b', 'Second one.', { needs: ['a'] }), pair('bugs', 'a', 'First one.', {}),
    pair('app', 'a', 'First one.', { done: { sha: 'abc1234' } }, 'done/'))
  const q = await queue(io, filesOf(io), null, null)
  expect(q.next.find((i) => i.title === 'Second one')).not.toHaveProperty('waits')
})
