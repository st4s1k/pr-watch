// The daily groom's questions, only while their item is still in a list (the Queue, the Bugs, Waiting, the inboxes,
// the tools' queue): an ask whose item the maintainer dropped by hand is not shown, one whose item is still there is,
// tagged right after its title or not. Nothing real is read: a made-up world (world.ts).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { stillAsked } from '../hooks/reader/asks.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { read } from '../hooks/reader/progress.ts'
import { queue } from '../hooks/reader/queue.ts'
import { text } from '../hooks/reader/words.ts'
import { fakeIo, STATE, TOOLS } from './world.ts'

const MAIN = '# Work\n\n## Queue (in order)\n\n1. **A feature.** *(M · feature)* Text.\n\n## Bugs (in order)\n\n'
  + '1. **A bug on main.** *(S · bug)* Text.\n2. **A bug told in full first.** Its story, then its tag. *(S · bug)*\n\n'
  + '## Waiting for the maintainer\n\nWhat waits.\n\n- **A parked one.** Why.\n\n## Done\n\n- **Shipped long ago.** abc1234.\n'
const WORK = '# Tools queue\n\n## Queue (in order)\n\n1. **A tools item.** *(S · bug)* Text.\n\n'
  + '## Waiting for the maintainer\n\n- **A parked tools item.** Why.\n'
const ask = (list: string, title: string) => ({ list, title, why: 'shipped?' })
const groomed = (...asks: ReturnType<typeof ask>[]) => JSON.stringify({ at: '2026-10-07T03:10:00', dropped: [ask('queue', 'Gone')], asks })
const titles = (g: { asks: { title: string }[] } | null | undefined) => g?.asks.map((a) => a.title)

// The case seen on 2026-10-07: bugs in the inbox asked about, one then dropped by hand (moved to inbox/bugs/done)
const world = (groom: string, main = MAIN) => fakeIo({
  files: { [STATE + '/groom.json']: groom, [TOOLS + '/work.md']: WORK,
    [TOOLS + '/inbox/bugs/11-in-the-inbox.item']: '**In the inbox.** Its story first. *(S · bug)*\n',
    [TOOLS + '/inbox/bugs/done/15-dropped-by-hand.item.dropped']: '**Dropped by hand.** *(S · bug)* Text.\n' },
  runs: (argv) => (argv.includes('show') && argv.some((a) => a.endsWith(':WORK.md')) ? main : undefined),
})

test('an ask whose item was dropped by hand is not shown; one whose item is still in a list is', async () => {
  const { data } = await read(world(groomed(ask('bugs', 'Dropped by hand'), ask('bugs', 'In the inbox'), ask('bugs', 'A bug on'),
    ask('bugs', 'A bug told in full first'), ask('queue', 'A feature'), ask('waiting', 'A parked one'),
    ask('tools', 'A tools item'), ask('tools', 'A parked tools item'), ask('queue', 'Shipped long ago'))), { json: false, peek: true })
  expect(titles(data.queue?.groom)).toEqual(['In the inbox', 'A bug on', 'A bug told in full first', 'A feature', 'A parked one',
    'A tools item', 'A parked tools item'])
  const said = text(data, 'today').join('\n')    // /progress's lines
  expect(said).toMatch(/\n  1\. Drop bug "In the inbox"\? Shipped\?\n/)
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

test("WORK.md not read: every ask stays, as no list could say its item is gone", async () => {
  const io = world(groomed(ask('bugs', 'Dropped by hand'), ask('queue', 'A feature')), '')
  expect(titles((await queue(io, filesOf(io), null, null)).groom)).toEqual(['Dropped by hand', 'A feature'])
})

test('an ask matches its item by full title or title start, with or without the closing dot; an empty one matches none', () => {
  const groom = { when: 'Mon 03:10', dropped: 2, asks: [ask('queue', 'A bug.'), ask('queue', 'A b'), ask('queue', ''), ask('queue', 'A bugs')] }
  expect(stillAsked(groom, ['A bug.'])).toEqual({ ...groom, asks: [ask('queue', 'A bug.'), ask('queue', 'A b')] })
  expect(stillAsked(null, ['A bug'])).toBeNull()
})

test("a Waiting entry whose text file is gone is marked, one whose file is on disk is not", async () => {
  const entry = (n: string) => `- **Entry ${n}.** Parked by the queue runner on 2026-10-25 10:00: why; nothing was built. Its text: \`dev/parked/${n}.item\`.\n`
  const main = MAIN.replace('- **A parked one.** Why.\n', entry('kept') + entry('sorted'))
  const io = fakeIo({ files: { [STATE + '/groom.json']: groomed(), [TOOLS + '/work.md']: WORK, [TOOLS + '/parked/kept.item']: '**Entry kept.**\n' },
    runs: (argv) => (argv.includes('show') && argv.some((a) => a.endsWith(':WORK.md')) ? main : undefined) })
  const q = await queue(io, filesOf(io), null, null)
  expect(q.questions?.map((p) => [p.title, !!p.gone])).toEqual([['Entry kept.', false], ['Entry sorted.', true]])
})
