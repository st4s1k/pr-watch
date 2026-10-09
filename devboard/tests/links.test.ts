// Links the terminal opens on ⌘Click: a run of text with an href draws a Link inside its Text, the same width; one
// without draws none. A release's version opens its GitHub page, an item's commit its commit page (pr-watch's
// origin), a queue item's title its spec file, an error's message its record's link.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData } from '../hooks/model.ts'
import { natural, textOf } from '../hooks/layout.ts'
import { commitLink, fileLink, pageLink, releaseLink, webOf } from '../hooks/links.ts'
import { Line } from '../hooks/ui/Line.tsx'
import { BUILDING_FLIGHT, RUNNING, SHIPPING, SHIPPING_FLIGHT, TOOLS_HELD, WITH_ERRORS } from './fixtures.ts'
import { board, drawPart, findAll, fits, must, pane, said, start, stubs } from './kit.tsx'
import type { Node } from '../hooks/layout.ts'

const WEB = 'https://github.example.com/owner/pr-watch'
const SPEC = '/Users/dev/Workspace/pr-watch-tools/specs/board-ghostty.md'
const PUSHED = { ...SHIPPING_FLIGHT, pushed: '83201e2' }                // the item on main
const hrefs = (n: Node) => findAll(n, 'Link').map((l) => [textOf(l), l.props?.href])
const starts = (n: Node) => hrefs(n).map(([t, href]) => [String(t).slice(0, 12), href])   // a long title or message is cut

test('a run with an href draws a Link inside its Text, as wide as without; a run without draws none', () => {
  const line = (href?: string) => drawPart(() => Line({ key: 'l', width: 40, segs: [{ t: 'see ' }, { t: 'v1.72.3', b: true, href }] }))
  const linked = line(WEB)
  expect(hrefs(linked)).toEqual([['v1.72.3', WEB]])
  expect(findAll(linked, 'Text').at(-1)?.props?.bold).toBe(true)          // the Text keeps its look, the Link is inside
  expect(said(linked)).toBe('see v1.72.3')
  expect(natural(linked)).toBe(natural(line()))
  expect(findAll(line(), 'Link')).toEqual([])
})

test('a link cut at the line\'s width keeps its href and ends with …', () => {
  const cut = drawPart(() => Line({ key: 'l', width: 8, segs: [{ t: 'A long title', href: WEB }] }))
  expect(hrefs(cut)).toEqual([['A long …', WEB]])
})

test('the four kinds: a release, a commit, a spec, an error, each to its own place', () => {
  const d: BoardData = { ...WITH_ERRORS, web: WEB, flight: PUSHED,
    queue: { ...SHIPPING.queue!, next: SHIPPING.queue!.next.map((i, k) => (k ? i : { ...i, spec: SPEC })) } }
  for (const cols of [60, 140]) {
    const b = board(d, cols, { errors: true })
    fits(b, cols)
    expect(hrefs(must(b, 'r0'))).toEqual([['v1.72.3', WEB + '/releases/tag/v1.72.3']])
    expect(hrefs(must(b, 'f-meta'))).toEqual([[' 83201e2 ', WEB + '/commit/83201e2']])
    expect(starts(must(b, 'queue0'))).toEqual([['A push the c', 'file://' + SPEC]])
    expect(hrefs(must(b, 'queue1'))).toEqual([])                         // no spec, no link
    expect(starts(must(b, 'e-1'))).toEqual([['Background r', 'https://example.test/pull/1']])
    expect(hrefs(must(b, 'e-0'))).toEqual([])                            // no link in its record
  }
})

test('the engine draws them in the pane, in the terminal and the desktop app', async ($, on) => {
  stubs(on, [{ ...SHIPPING, web: WEB, flight: PUSHED }])
  await start($)
  await $.command.run({ command: 'devboard', args: '' } as never)
  for (const surface of ['terminal', 'desktop'] as const) {
    const ui = await $.ui.mount({ ...pane(140), surface } as never)
    const links = (await ui.findAll({ type: 'Link' })).map((l) => [l.children.join(''), l.props.href])
    expect(links).toContainEqual(['v1.72.3', WEB + '/releases/tag/v1.72.3'])
    expect(links).toContainEqual([' 83201e2 ', WEB + '/commit/83201e2'])
    expect(await ui.find({ type: 'Text', text: ' 83201e2 ' })).toBeDefined()   // a Text holding a link shows its words
  }
})

test('a commit is a link once on GitHub: none before the push, the hash on main after a replay over it', () => {
  expect(hrefs(must(board({ ...SHIPPING, web: WEB }, 140), 'f-meta'))).toEqual([])                       // checked, not pushed
  expect(hrefs(must(board({ ...SHIPPING, web: WEB, flight: { ...SHIPPING_FLIGHT, pushed: '9f1c2d3' } }, 140), 'f-meta')))
    .toEqual([[' 83201e2 ', WEB + '/commit/9f1c2d3']])
  expect(hrefs(must(board({ ...SHIPPING, web: WEB, flight: BUILDING_FLIGHT }, 140), 'f-meta'))).toEqual([])   // being built: no chip
})

test('the last release, while nothing is in flight, opens its page too', () => {
  const b = board({ ...RUNNING, flight: null, web: WEB }, 120)
  expect(hrefs(must(b, 'f-last'))).toEqual([['v1.72.3', WEB + '/releases/tag/v1.72.3']])
})

test('without the repo\'s address no version or commit is a link; the tools\' queue links its specs, its commit never', () => {
  const b = board({ ...SHIPPING, web: null, flight: PUSHED }, 140)
  expect(hrefs(must(b, 'r0'))).toEqual([])
  expect(hrefs(must(b, 'f-meta'))).toEqual([])
  const tools = { ...TOOLS_HELD, queue: { ...TOOLS_HELD.queue, next: TOOLS_HELD.queue.next.map((i) => ({ ...i, spec: SPEC })) },
    flight: { ...TOOLS_HELD.flight!, commit: 'abc1234', pushed: 'abc1234' } }
  const t = board({ ...SHIPPING, web: WEB, tools }, 140, { tools: true })
  expect(hrefs(must(t, 'tools0'))[0]?.[1]).toBe('file://' + SPEC)
  expect(said(must(t, 'tf-meta'))).toContain('abc1234')
  expect(hrefs(must(t, 'tf-meta'))).toEqual([])
})

test("the repo's web address from its origin, any way it is written; nothing for what is no repo", () => {
  for (const origin of ['git@github.example.com:owner/pr-watch.git', 'git@github.example.com:owner/pr-watch',
    'ssh://git@github.example.com/owner/pr-watch.git', 'ssh://git@github.example.com:22/owner/pr-watch',
    'https://github.example.com/owner/pr-watch.git', 'https://user@github.example.com/owner/pr-watch/', ' https://github.example.com/owner/pr-watch\n']) {
    expect([origin, webOf(origin)]).toEqual([origin, WEB])
  }
  for (const origin of ['', '/Users/dev/repos/pr-watch', 'file:///Users/dev/pr-watch.git', 'https://github.example.com/pr-watch',
    'git@github.example.com:a/b/c']) {
    expect([origin, webOf(origin)]).toEqual([origin, ''])
  }
})

test('each link as the terminal gets it', () => {
  expect(releaseLink(WEB, 'v1.72.3')).toBe(WEB + '/releases/tag/v1.72.3')
  expect(releaseLink('', 'v1.72.3')).toBeUndefined()
  expect(commitLink(WEB, '83201e2')).toBe(WEB + '/commit/83201e2')
  expect(commitLink(WEB, 'not a sha')).toBeUndefined()
  expect(commitLink(null, '83201e2')).toBeUndefined()
  expect(fileLink('/Users/dev/My Specs/a#b.md')).toBe('file:///Users/dev/My%20Specs/a%23b.md')
  expect(fileLink('specs/a.md')).toBeUndefined()
  expect(fileLink(undefined)).toBeUndefined()
  expect(pageLink('https://example.test/pull/1')).toBe('https://example.test/pull/1')
  expect(pageLink('javascript:alert(1)')).toBeUndefined()
  expect(pageLink(null)).toBeUndefined()
})
