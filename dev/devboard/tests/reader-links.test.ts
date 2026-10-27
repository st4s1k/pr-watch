// Where the board's links go, as the reader finds it: each queue item's spec (the specs/<name>.md its own text names
// after "Spec:", in the tools' folder), for PR Watch's lanes and the tools' queue; pr-watch's web address from its
// origin. Nothing real is read: a made-up world (world.ts).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { read } from '../hooks/reader/progress.ts'
import { queue } from '../hooks/reader/queue.ts'
import { folderItems } from '../hooks/reader/queuefolder.ts'
import { specOf } from '../hooks/reader/spec.ts'
import { tools, toolsQueue } from '../hooks/reader/tools.ts'
import { fakeIo, TOOLS } from './world.ts'

const Q = TOOLS + '/queue/'
const ITEMS = {                                         // the queue folders' item files
  [Q + 'app/a.item']: '**My tickets, part 2.** *(L · feature)* Text.\n   Spec: specs/mytickets.md (part 2)\n',
  [Q + 'app/b.item']: '**A bottom pad.** *(S · bug)* The look: specs/card-bottom-pad-1.png. Spec: specs/card-bottom-pad-1.png\n',
  [Q + 'app/c.item']: '**Its spec on the next line.** *(S · polish)* Text. Spec:\n   specs/wrapped.md.\n',
  [Q + 'bugs/a.item']: '**A bug with no spec.** *(S · bug)* Text.\n',
  [Q + 'tools/a.item']: '**Block bars in Ghostty.** *(M · feature)* Text. Spec: specs/board-ghostty.md (picture specs/board-ghostty.png).\n',
  [Q + 'tools/b.item']: '**No spec here.** *(S · bug)* Text.\n',
}

test("an item's spec: the specs/<name>.md after its \"Spec:\", across a line's end too; none, or a picture, gives none", () => {
  const of = (file: string, title: string) => specOf(TOOLS, ITEMS[Q + file]!, title)
  expect(of('app/a.item', 'My tickets, part 2')).toBe(TOOLS + '/specs/mytickets.md')
  expect(of('app/c.item', 'Its spec on the next line')).toBe(TOOLS + '/specs/wrapped.md')
  expect(of('app/b.item', 'A bottom pad')).toBe('')
  expect(of('bugs/a.item', 'A bug with no spec')).toBe('')
  expect(of('bugs/a.item', 'Not in the file')).toBe('')
})

const SPECS = Object.fromEntries(['mytickets', 'wrapped', 'board-ghostty'].map((n) => [TOOLS + '/specs/' + n + '.md', '# ' + n]))

test("PR Watch's lanes and the tools' queue: each item with its spec, in the tools' folder; one without has none", async () => {
  const io = fakeIo({ files: { ...ITEMS, ...SPECS } })
  const lists = await queue(io, filesOf(io), null, null)
  expect(lists.next.map((i) => [i.title, i.spec])).toEqual([['A bottom pad', undefined],      // the small ones first
    ['Its spec on the next line', TOOLS + '/specs/wrapped.md'], ['My tickets, part 2', TOOLS + '/specs/mytickets.md']])
  expect(lists.bugs.map((i) => i.spec)).toEqual([undefined])
  expect((await tools(io, filesOf(io), [], [])).queue.next.map((i) => i.spec)).toEqual([undefined, TOOLS + '/specs/board-ghostty.md'])
  const found = (await folderItems(io, filesOf(io), 'tools'))!
  expect(toolsQueue(found, { item: 'Block bars in Ghostty', size: 'M', kind: 'feature', stage: 'build' }, TOOLS).next[0])
    .toEqual({ n: 1, title: 'Block bars in Ghostty', size: 'M', kind: 'feature', building: true, spec: TOOLS + '/specs/board-ghostty.md' })
})

test('a spec named but not on disk is no link', async () => {
  const io = fakeIo({ files: { ...ITEMS, [TOOLS + '/specs/mytickets.md']: '# mytickets' } })
  expect((await queue(io, filesOf(io), null, null)).next.map((i) => i.spec)).toEqual([undefined, undefined, TOOLS + '/specs/mytickets.md'])
  expect((await tools(io, filesOf(io), [], [])).queue.next.map((i) => i.spec)).toEqual([undefined, undefined])
})

test("the board's read has pr-watch's web address, from its origin; none when it has no origin", async () => {
  const world = (origin: string) => fakeIo({
    runs: (argv) => (argv.includes('get-url') && argv.includes('origin') ? origin + '\n' : undefined) })
  expect((await read(world('git@github.example.com:owner/pr-watch.git'), { json: true, peek: true })).data.web)
    .toBe('https://github.example.com/owner/pr-watch')
  expect((await read(world(''), { json: true, peek: true })).data.web).toBe('')
})
