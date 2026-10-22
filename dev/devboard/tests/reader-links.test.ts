// Where the board's links go, as the reader finds it: each queue item's spec (the specs/<name>.md its own text names
// after "Spec:", in the tools' folder), for PR Watch's lanes and the tools' queue; pr-watch's web address from its
// origin. Nothing real is read: a made-up world (world.ts).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { read } from '../hooks/reader/progress.ts'
import { queue } from '../hooks/reader/queue.ts'
import { specOf } from '../hooks/reader/spec.ts'
import { inList, tools, toolsQueue } from '../hooks/reader/tools.ts'
import { fakeIo, TOOLS } from './world.ts'

const MAIN = '# Work\n\n## Queue (in order)\n\n'
  + '1. **My tickets, part 2.** *(L · feature)* Text.\n   Spec: specs/mytickets.md (part 2)\n'
  + '2. **A bottom pad.** *(S · bug)* The look: specs/card-bottom-pad-1.png. Spec: specs/card-bottom-pad-1.png\n'
  + '3. **Its spec on the next line.** *(S · polish)* Text. Spec:\n   specs/wrapped.md.\n\n'
  + '## Bugs (in order)\n\n1. **A bug with no spec.** *(S · bug)* Text.\n\n## Done\n'
const WORK = '# Tools queue\n\n## Queue (in order)\n\n'
  + '1. **Block bars in Ghostty.** *(M · feature)* Text. Spec: specs/board-ghostty.md (picture specs/board-ghostty.png).\n'
  + '2. **No spec here.** *(S · bug)* Text.\n\n## Waiting for the maintainer\n\n## Done\n'

test("an item's spec: the specs/<name>.md after its \"Spec:\", across a line's end too; none, or a picture, gives none", () => {
  expect(specOf(TOOLS, MAIN, 'My tickets, part 2')).toBe(TOOLS + '/specs/mytickets.md')
  expect(specOf(TOOLS, MAIN, 'Its spec on the next line')).toBe(TOOLS + '/specs/wrapped.md')
  expect(specOf(TOOLS, MAIN, 'A bottom pad')).toBe('')
  expect(specOf(TOOLS, MAIN, 'A bug with no spec')).toBe('')        // not the item before it's
  expect(specOf(TOOLS, MAIN, 'Not in the file')).toBe('')
})

const SPECS = Object.fromEntries(['mytickets', 'wrapped', 'board-ghostty'].map((n) => [TOOLS + '/specs/' + n + '.md', '# ' + n]))

test("PR Watch's lanes and the tools' queue: each item with its spec, in the tools' folder; one without has none", async () => {
  const io = fakeIo({ files: { [TOOLS + '/work.md']: WORK, ...SPECS },
    runs: (argv) => (argv.includes('show') && argv.some((a) => a.endsWith(':WORK.md')) ? MAIN : undefined) })
  const lists = await queue(io, filesOf(io), null, null)
  expect(lists.next.map((i) => [i.title, i.spec])).toEqual([['My tickets, part 2', TOOLS + '/specs/mytickets.md'],
    ['A bottom pad', undefined], ['Its spec on the next line', TOOLS + '/specs/wrapped.md']])
  expect(lists.bugs.map((i) => i.spec)).toEqual([undefined])
  expect(toolsQueue(inList(WORK), null, [], TOOLS).next.map((i) => i.spec)).toEqual([TOOLS + '/specs/board-ghostty.md', undefined])
  expect((await tools(io, filesOf(io), [], [])).queue.next.map((i) => i.spec)).toEqual([TOOLS + '/specs/board-ghostty.md', undefined])
  expect(toolsQueue(inList(WORK), { item: 'Block bars in Ghostty', size: 'M', kind: 'feature', stage: 'build' }, [], TOOLS).next[0])
    .toEqual({ n: 1, title: 'Block bars in Ghostty', size: 'M', kind: 'feature', building: true, spec: TOOLS + '/specs/board-ghostty.md' })
})

test('a spec named but not on disk is no link', async () => {
  const io = fakeIo({ files: { [TOOLS + '/work.md']: WORK, [TOOLS + '/specs/mytickets.md']: '# mytickets' },
    runs: (argv) => (argv.includes('show') && argv.some((a) => a.endsWith(':WORK.md')) ? MAIN : undefined) })
  expect((await queue(io, filesOf(io), null, null)).next.map((i) => i.spec)).toEqual([TOOLS + '/specs/mytickets.md', undefined, undefined])
  expect((await tools(io, filesOf(io), [], [])).queue.next.map((i) => i.spec)).toEqual([undefined, undefined])
})

test("the board's read has pr-watch's web address, from its origin; none when it has no origin", async () => {
  const world = (origin: string) => fakeIo({ files: { [TOOLS + '/work.md']: WORK },
    runs: (argv) => (argv.includes('get-url') && argv.includes('origin') ? origin + '\n' : undefined) })
  expect((await read(world('git@github.example.com:owner/pr-watch.git'), { json: true, peek: true })).data.web)
    .toBe('https://github.example.com/owner/pr-watch')
  expect((await read(world(''), { json: true, peek: true })).data.web).toBe('')
})
