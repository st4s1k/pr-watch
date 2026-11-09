// The queue item as a small JSON file (devboard/hooks/reader/item.ts, runner/ts/item.mjs): the check, the read and write, the orphan check and
// the conversion of one old .item text. Run: node --no-warnings --test runner/ts/tests/item.test.mjs
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { checkItem, fromText, isRefused, orphans, textOf, toJson, whereOf } from '../../../devboard/hooks/reader/item.ts'
import { order } from '../../../devboard/hooks/reader/order.ts'
import { convertAll, deletePair, doneIds, moveItem, onceTo, readAll, readItem, writeItem, writePair } from '../item.mjs'
import { tempDir } from './tempdir.mjs'

const simple = { id: 'a-b', title: 'A title', size: 'S', kind: 'bug', lane: 'tools', content: ['items/a-b.md'],
  queued: '2026-10-27 12:00' }
const full = { ...simple, pinned: true, confirmed: ['the maintainer, 2026-10-27, "yes"'], waits: ['a release'],
  needs: ['other-one'], group: 'state-machine',
  steps: [{ id: 's1', title: 'Part one', content: ['items/a-b-s1.md'], done: 'abc1234' }, { id: 's2', title: 'Part two' }],
  valuable: 'it saves a build', parked: { at: '2026-10-27 13:00', why: 'a question' },
  cut: { at: '2026-10-27 14:00', why: 'not needed' }, done: { sha: 'abc1234', version: 'v1.2.3' } }
const text = (item) => JSON.stringify(item)
const put = (root, rel, content) => { mkdirSync(dirname(join(root, rel)), { recursive: true }); writeFileSync(join(root, rel), content) }

test('parity is a kind of its own', () => {
  assert.ok(!isRefused(checkItem({ ...simple, kind: 'parity' }, 'tools/a-b.json')))
  assert.ok(!isRefused(fromText('a', 'refactor', '**T** *(S · parity)*\n', TITLES)))
})

test('any one-word kind is accepted and shown as written; an empty or two-word kind is refused', () => {
  const got = checkItem({ ...simple, kind: 'ui-fix' }, 'tools/a-b.json')
  assert.ok(!isRefused(got) && got.kind === 'ui-fix')
  assert.ok(toJson(got).includes('"kind": "ui-fix"'))
  assert.ok(textOf(got, '').includes('*(S · ui-fix)*'))
  assert.ok(!isRefused(fromText('a', 'tools', '**T** *(S · weird)*\n', TITLES)))
  for (const kind of ['', 'two words', 'two-Words', 'Weird', 'a_b', 'a-', 3]) assert.ok(isRefused(checkItem({ ...simple, kind }, 'tools/a-b.json')), String(kind))
})

test('where a path is: its state, its lane and its id', () => {
  assert.deepEqual(whereOf('tools/a.json'), { state: 'queued', lane: 'tools', id: 'a' })
  assert.deepEqual(whereOf('parked/app/b.c.json'), { state: 'parked', lane: 'app', id: 'b.c' })
  assert.deepEqual(whereOf('later/tests/x.json'), { state: 'later', lane: 'tests', id: 'x' })
  assert.deepEqual(whereOf('done/bugs/x.json'), { state: 'done', lane: 'bugs', id: 'x' })
  for (const rel of ['x.json', 'other/x.json', 'tools/x.item', 'done/x.json', 'tools/sub/x.json']) assert.ok(isRefused(whereOf(rel)), rel)
})

test('round trip: an item with every field is written and read back the same', (t) => {
  const root = tempDir(t, 'item-round')
  const item = { ...full, id: 'a-b' }
  const rel = writeItem(root, 'done', item)
  assert.equal(rel, 'done/tools/a-b.json')
  assert.deepEqual(readItem(root, rel), item)
})

test('a simple item\'s JSON holds only its needed fields and the queued time, in field order, 2-space indent', (t) => {
  const root = tempDir(t, 'item-simple')
  const item = { ...simple, confirmed: [], waits: [], needs: [], steps: [] }
  const rel = writeItem(root, 'queued', item)
  assert.equal(rel, 'tools/a-b.json')
  const written = readFileSync(join(root, rel), 'utf8')
  assert.deepEqual(Object.keys(JSON.parse(written)), ['id', 'title', 'size', 'kind', 'lane', 'content', 'queued'])
  assert.equal(written, toJson(item))
  assert.ok(written.endsWith('}\n') && written.includes('\n  "id": "a-b"'))
  assert.deepEqual(readItem(root, rel), item)                      // the lists are back, empty
})

test('a fault is one plain line naming the key or the value', () => {
  const faults = [
    [{ kind: 'two words' }, 'tools/a-b.json: kind "two words" is not one word of lowercase letters and hyphens'],
    [{ size: 'XXL' }, 'size "XXL"'], [{ pinned: false }, 'pinned false'], [{ foo: 1 }, 'tools/a-b.json: unknown key "foo"'],
    [{ id: 'a' }, 'tools/a-b.json: id "a" is not its file name "a-b"'],
    [{ lane: 'app' }, 'tools/a-b.json: lane "app" but its folder is tools'],
    [{ title: undefined }, 'tools/a-b.json: no title'], [{ title: 'two\nlines' }, 'title'], [{ content: [] }, 'content'],
    [{ content: ['items/../x.md'] }, '..'], [{ content: ['x.md'] }, '"x.md"'], [{ queued: 'yesterday' }, '"yesterday"'],
    [{ done: {} }, 'done'], [{ done: { sha: 'zz' } }, '"zz"'], [{ done: { version: '1.2' } }, '"1.2"'],
    [{ needs: ['ok', 'bad id'] }, '"bad id"'], [{ steps: [{ id: 's' }] }, 'steps'], [{ parked: { at: 'x', why: 'y' } }, 'parked']]
  for (const [change, says] of faults) {
    const got = checkItem({ ...simple, ...change }, 'tools/a-b.json')
    assert.ok(isRefused(got), JSON.stringify(change))
    assert.ok(!got.refused.includes('\n') && got.refused.includes(says), got.refused)
  }
  assert.ok(isRefused(checkItem([1], 'tools/a-b.json')))
  assert.ok(isRefused(checkItem(simple, 'a-b.json')))
})

test('a file that is missing or not JSON is refused with the error\'s first line', (t) => {
  const root = tempDir(t, 'item-bad')
  put(root, 'tools/a-b.json', '{ not json')
  const got = readItem(root, 'tools/a-b.json')
  assert.ok(isRefused(got) && got.refused.startsWith('tools/a-b.json: ') && !got.refused.includes('\n'), got.refused)
  assert.ok(isRefused(readItem(root, 'tools/none.json')))
})

const entry = (rel, item) => ({ rel, item })
const lists = { confirmed: [], waits: [], needs: [], steps: [] }
const A = { ...simple, ...lists, id: 'a', content: ['items/a.md'] }
const B = { ...simple, ...lists, id: 'b', content: ['items/b.md', 'items/b-notes.md'], steps: [{ id: 's', title: 't', content: ['items/b-s.md'] }] }

test('orphans: a clean set gives none', () => {
  const found = [entry('tools/a.json', A), entry('done/tools/b.json', B)]
  assert.deepEqual(orphans(found, ['items/a.md', 'items/b.md', 'items/b-notes.md', 'items/b-s.md']), [])
})

test('orphans: an .md no item names, a content path with no .md, one id in two folders', () => {
  const found = [entry('tools/a.json', A), entry('done/tools/a.json', A)]
  const got = orphans(found, ['items/a.md', 'items/lost.md'])
  assert.equal(got.length, 2)
  assert.ok(got.some((l) => l.includes('items/lost.md')))
  assert.ok(got.some((l) => l.includes('"a"') && l.includes('tools/a.json') && l.includes('done/tools/a.json')))
  const missing = orphans([entry('tools/b.json', B)], ['items/b.md'])
  assert.equal(missing.length, 2)
  assert.ok(missing.some((l) => l.includes('items/b-notes.md')) && missing.some((l) => l.includes('items/b-s.md')))
})

test('readAll: every state\'s folder and every .md, its faults and its orphans', (t) => {
  const root = tempDir(t, 'item-all')
  writeItem(root, 'queued', A)
  writeItem(root, 'parked', { ...simple, ...lists, id: 'p', lane: 'app', content: ['items/p.md'] })
  writeItem(root, 'later', { ...simple, ...lists, id: 'l', content: ['items/l.md'] })
  writeItem(root, 'done', { ...simple, ...lists, id: 'd', lane: 'tests', content: ['items/d.md'] })
  for (const id of ['a', 'p', 'l', 'd', 'extra']) put(root, `items/${id}.md`, 'x\n')
  put(root, 'tools/broken.json', text({ ...simple, id: 'broken', kind: 'no pe' }))
  const got = readAll(root)
  assert.deepEqual(got.items.map((f) => f.rel).sort(), ['done/tests/d.json', 'later/tools/l.json', 'parked/app/p.json', 'tools/a.json'])
  assert.equal(got.refused.length, 1)
  assert.ok(got.refused[0].includes('tools/broken.json') && got.refused[0].includes('"no pe"'))
  assert.ok(got.orphans.some((l) => l.includes('items/extra.md')))
  assert.deepEqual(readdirSync(join(root, 'items')).length, 5)
})

test('readAll: a root with nothing in it gives nothing', (t) => {
  assert.deepEqual(readAll(tempDir(t, 'item-none')), { items: [], refused: [], orphans: [] })
})

const TITLES = new Map([['Other one', 'other-one'], ['A "quoted" title', 'quoted'], ['Short title', 'short-title']])
const conv = (body, id = 'a-b') => fromText(id, 'tools', `**A title with "quotes" and a stop.** *(M · behaviour)* First words.\n${body}`, TITLES)

test('conversion: the title, size and kind from line 1, the rest to the .md', () => {
  const got = fromText('a-b', 'tools', '**A title with "quotes" and a stop.** *(S · docs)* First words.\nMore words.\n', TITLES)
  assert.ok(!isRefused(got))
  assert.deepEqual(got.item, { id: 'a-b', title: 'A title with "quotes" and a stop.', size: 'S', kind: 'docs', lane: 'tools',
    content: ['items/a-b.md'], confirmed: [], waits: [], needs: [], steps: [] })
  assert.equal(got.md, 'First words.\nMore words.\n')
  assert.equal(got.later, false)
  assert.deepEqual(got.notes, [])
})

test('conversion: a title that runs onto the next line', () => {
  const got = fromText('a', 'tools', '**A title that\nruns on** *(L · feature)*\nBody.\n', TITLES)
  assert.equal(got.item.title, 'A title that runs on')
  assert.equal(got.md, 'Body.\n')
})

test('conversion: Queued, Pinned first, two Confirmed lines', () => {
  const got = conv('Queued: 2026-10-27 12:34\nPinned: first (the maintainer, 2026-10-27: "now")\nConfirmed: the maintainer, 2026-10-26, "yes".\n  Confirmed: the maintainer, 2026-10-27, "ok"\nBody line.\n')
  assert.equal(got.item.queued, '2026-10-27 12:34')
  assert.equal(got.item.pinned, true)
  assert.deepEqual(got.item.confirmed, ['the maintainer, 2026-10-26, "yes".', 'the maintainer, 2026-10-27, "ok"'])
  assert.equal(got.md, 'First words.\nBody line.\n')
  assert.deepEqual(got.notes, [])
})

test('conversion: Pinned after a title becomes needs; an unknown title stays in the .md with a note', () => {
  const right = conv('Pinned: right after "Other one" (why)\n')
  assert.deepEqual(right.item.needs, ['other-one'])
  assert.equal(right.item.pinned, undefined)
  assert.equal(right.md, 'First words.\n')
  assert.equal(conv('Pinned: after "A \\"quoted\\" title"\n').notes.length, 1)
  assert.deepEqual(conv('Pinned: right after "A "quoted" title." and "more" (why)\n').item.needs, ['quoted'])   // full stop off, quotes inside
  const unknown = conv('Pinned: right after "Nobody"\n')
  assert.deepEqual(unknown.item.needs, [])
  assert.equal(unknown.notes.length, 1)
  assert.ok(unknown.notes[0].includes('Nobody'))
  assert.ok(unknown.md.includes('Pinned: right after "Nobody"'))
})

test('conversion: Pinned last and Placed last go to the later folder', () => {
  for (const line of ['Pinned: last', 'Placed: last (the maintainer, 2026-10-22: "later")']) {
    const got = conv(line + '\n')
    assert.equal(got.later, true, line)
    assert.equal(got.item.pinned, undefined)
    assert.equal(got.md, 'First words.\n')
  }
})

test('conversion: Parked, cut and Done lines', () => {
  const cut = conv('Parked: 2026-10-22 23:24 · cut: dropped in a groom\n')
  assert.deepEqual(cut.item.cut, { at: '2026-10-22 23:24', why: 'dropped in a groom' })
  assert.equal(cut.item.parked, undefined)
  const parked = conv('Parked: 2026-10-22 23:24 · a question; its branch: tools/x\n')
  assert.deepEqual(parked.item.parked, { at: '2026-10-22 23:24', why: 'a question; its branch: tools/x' })
  assert.equal(parked.item.cut, undefined)
  assert.deepEqual(conv('Done: v1.212.3\n').item.done, { version: 'v1.212.3' })
  assert.deepEqual(conv('Done: v1.255.2 (2b295199c)\n').item.done, { sha: '2b295199c', version: 'v1.255.2' })
  assert.deepEqual(conv('Shipped: d389efd\n').item.done, { sha: 'd389efd' })
  for (const got of [cut, parked]) assert.equal(got.md, 'First words.\n')
  const none = conv('Done: yesterday\n')
  assert.equal(none.item.done, undefined)
  assert.equal(none.notes.length, 1)
  assert.ok(none.md.includes('Done: yesterday'))
})

test('conversion: Needs and Waits item lines become needs, any other Waits stays a wait, Valuable is kept', () => {
  const got = conv('Needs: item sm-step6-3 done\nWaits: item alive-one-check done\nWaits: the usage gate opens\nValuable: it saves a build\n')
  assert.deepEqual(got.item.needs, ['sm-step6-3', 'alive-one-check'])
  assert.deepEqual(got.item.waits, ['the usage gate opens'])
  assert.equal(got.item.valuable, 'it saves a build')
  assert.equal(got.md, 'First words.\n')
  assert.deepEqual(got.notes, [])
})

test('conversion: a line it cannot map stays in the .md with a note; a repeated one-value line too', () => {
  const got = conv('Needs: the maintainer\nPinned: 7\nParked: soon\nQueued: 2026-10-27 12:00\nQueued: 2026-10-28 12:00\nValuable: a\nValuable: b\n')
  assert.equal(got.notes.length, 4)
  assert.ok(got.md.includes('Needs: the maintainer') && got.md.includes('Pinned: 7') && got.md.includes('Parked: soon'))
  assert.ok(got.md.includes('Queued: 2026-10-28 12:00') && !got.md.includes('Queued: 2026-10-27'))
})

test('conversion: a Confirmed line with a quote left open stays in the .md with a note; a tag in the body is no tag', () => {
  const wrapped = conv('Confirmed: the maintainer, "I want it but don\'t\ndecide the release" (2026-10-23)\n')
  assert.deepEqual(wrapped.item.confirmed, [])
  assert.equal(wrapped.notes.length, 1)
  const body = fromText('a', 'tools', '**T** x\nBody quotes *(L · docs)* here.\n', TITLES)   // a tag later in the text is read
  assert.deepEqual([body.item.size, body.item.kind, body.md, body.notes], ['L', 'docs', 'x\nBody quotes here.\n', []])
  assert.equal(conv('Pinned: last\nDone: v1.2.3\n').later, false)
})

test('a list that is null is refused; a state that is no state is not written', (t) => {
  assert.ok(isRefused(checkItem({ ...simple, needs: null }, 'tools/a-b.json')))
  assert.throws(() => writeItem(tempDir(t, 'item-state'), 'cut', { ...simple, ...lists }))
})

test('conversion: an unknown one-word kind is kept; no title is refused', () => {
  const kind = fromText('a', 'tools', '**T** *(S · kind)* x\n', TITLES)
  assert.ok(!isRefused(kind) && kind.item.kind === 'kind', JSON.stringify(kind))
  const size = fromText('a', 'tools', '**T** *(XL · bug)* x\n', TITLES)
  assert.ok(!isRefused(size) && size.item.size === 'XL', JSON.stringify(size))
  assert.ok(isRefused(fromText('a', 'tools', 'No bold *(S · bug)*\n', TITLES)))
  assert.ok(isRefused(fromText('A bad id', 'tools', '**T** *(S · bug)*\n', TITLES)))
})

test('conversion: a tag later in the text is read and taken out of the .md; no tag gives S and the lane\'s kind, with a note', () => {
  const line2 = fromText('a', 'tools', '**Error: x**\nIt broke. *(M · bug)* Fix it.\n', TITLES)
  assert.deepEqual([line2.item.size, line2.item.kind, line2.md, line2.notes], ['M', 'bug', 'It broke. Fix it.\n', []])
  for (const [lane, kind] of [['bugs', 'bug'], ['tests', 'bug'], ['app', 'behaviour'], ['tools', 'behaviour']]) {
    const none = fromText('a', lane, '**A title.** Words.\n', TITLES)
    assert.deepEqual([none.item.size, none.item.kind, none.md, none.notes], ['S', kind, 'Words.\n', [`a: no tag, made S · ${kind}`]], lane)
  }
  assert.ok(!isRefused(fromText('a', 'tools', '**T** x *(XL · bug)*\n', TITLES)))
  assert.ok(isRefused(fromText('a', 'tools', '*(S · bug)* no title\n', TITLES)))
})

test('textOf: each need is a Needs: item <id> done line', () => {
  const need = { ...simple, confirmed: [], waits: [], needs: ['other-one', 'gone'], steps: [] }
  const text = textOf(need, 'Body.\n')
  assert.ok(text.includes('Needs: item other-one done\nNeeds: item gone done\n') && !text.includes('Pinned: after'), text)
  const back = fromText('a-b', 'tools', text, new Map())
  assert.deepEqual(back.item.needs, ['other-one', 'gone'])
})

test('doneIds: the ids in done/ of every lane', (t) => {
  const root = tempDir(t, 'item-doneids')
  put(root, 'done/app/a.json', '{}')
  put(root, 'done/tools/b.json', '{}')
  put(root, 'tools/c.json', '{}')
  put(root, 'done/bugs/.hidden.json', '{}')
  assert.deepEqual([...doneIds(root)].sort(), ['a', 'b'])
  assert.deepEqual([...doneIds(join(root, 'nowhere'))], [])
})

test('conversion: the result passes the same check as a file', () => {
  const got = conv('Queued: 2026-10-27 12:34\nPinned: first\nDone: v1.2.3 (abcdef1)\nNeeds: item x done\nConfirmed: yes\n')
  assert.deepEqual(checkItem(JSON.parse(toJson(got.item)), 'tools/a-b.json'), got.item)
})

test('textOf: fromText reads back every field but group and steps, and the md', () => {
  const { group, steps, cut, parked, ...base } = full
  for (const why of [{ parked }, { cut }]) {
    const x = { ...base, ...why, steps: [] }
    const got = fromText('a-b', 'tools', textOf({ ...x, group, steps }, 'Body.\n'), TITLES)
    assert.ok(!isRefused(got), JSON.stringify(got))
    assert.deepEqual(got.item, x)
    assert.equal(got.md, 'Body.\n')
    assert.deepEqual(got.notes, [])
  }
})

test('no cast: no file that imports item.ts or item.mjs holds a cast to Item', () => {
  const here = dirname(new URL(import.meta.url).pathname)
  const roots = [join(here, '..'), join(here, '..', '..', '..', 'devboard', 'hooks')]
  let seen = 0
  for (const root of roots) {
    for (const name of readdirSync(root, { recursive: true })) {
      if (!/\.(ts|tsx|mjs)$/.test(name) || name.endsWith('item.test.mjs')) continue
      const body = readFileSync(join(root, name), 'utf8')
      if (!/from '[^']*\/item\.(ts|mjs)'/.test(body) && !name.endsWith('item.ts') && !name.endsWith('item.mjs')) continue
      seen++
      assert.ok(!/\bas Item\b/.test(body), name)
    }
  }
  assert.ok(seen >= 2)
})

const pairOf = { ...simple, ...lists }

test('moveItem changes only the JSON\'s folder and field; the .md stays', (t) => {
  const root = tempDir(t, 'item-move')
  const from = writePair(root, 'queued', pairOf, 'The prose.\n')
  assert.equal(from, 'tools/a-b.json')
  const rel = moveItem(root, from, 'parked', (i) => ({ ...i, parked: { at: '2026-10-27 13:00', why: 'a question' } }))
  assert.equal(rel, 'parked/tools/a-b.json')
  assert.ok(!existsSync(join(root, from)))
  assert.deepEqual(readItem(root, rel), { ...pairOf, parked: { at: '2026-10-27 13:00', why: 'a question' } })
  assert.equal(readFileSync(join(root, 'items/a-b.md'), 'utf8'), 'The prose.\n')
  assert.equal(moveItem(root, rel, 'parked'), rel)                 // the same folder: rewritten, not lost
  assert.ok(existsSync(join(root, rel)))
  assert.deepEqual(readdirSync(join(root, 'parked/tools')), ['a-b.json'])   // no .tmp left
})

test('moveItem with a change that breaks a field is refused and writes nothing', (t) => {
  const root = tempDir(t, 'item-move-bad')
  const from = writePair(root, 'queued', pairOf, 'x\n')
  const got = moveItem(root, from, 'done', (i) => ({ ...i, done: { sha: 'none' } }))
  assert.ok(isRefused(got) && got.refused.includes('"none"') && !got.refused.includes('\n'), JSON.stringify(got))
  assert.ok(existsSync(join(root, from)) && !existsSync(join(root, 'done')))
  assert.ok(isRefused(moveItem(root, 'tools/nowhere.json', 'done')))
  writePair(root, 'done', pairOf, 'older\n')                      // a record there already: not written over
  const taken = moveItem(root, from, 'done')
  assert.ok(isRefused(taken) && taken.refused.includes('already there'), JSON.stringify(taken))
  assert.ok(existsSync(join(root, from)))
  assert.ok(isRefused(writePair(root, 'queued', { ...pairOf, kind: 'no pe' }, 'x\n')))
})

test('deletePair takes both files; its undo puts both back', (t) => {
  const root = tempDir(t, 'item-delete')
  const item = { ...pairOf, content: ['items/a-b.md', 'items/a-b-notes.md'],
    steps: [{ id: 's1', title: 'One', content: ['items/a-b-s1.md'] }] }
  const rel = writePair(root, 'queued', item, 'The prose.\n')
  for (const n of ['a-b-notes', 'a-b-s1']) put(root, `items/${n}.md`, `${n}\n`)
  const undo = deletePair(root, rel)
  assert.ok(!existsSync(join(root, rel)))
  assert.deepEqual(readdirSync(join(root, 'items')), [])
  undo()
  assert.deepEqual(readItem(root, rel), item)
  assert.deepEqual(readdirSync(join(root, 'items')).sort(), ['a-b-notes.md', 'a-b-s1.md', 'a-b.md'])
  assert.equal(readFileSync(join(root, 'items/a-b-s1.md'), 'utf8'), 'a-b-s1\n')
})

test('onceTo says each line once', (t) => {
  const log = join(tempDir(t, 'item-once'), 'q.log')
  const once = onceTo(log)
  once('one'); once('one'); once('two')
  assert.deepEqual(readFileSync(log, 'utf8').trim().split('\n').map((l) => l.replace(/^\S+ \S+ /, '')),
    ['queue folder: one', 'queue folder: two'])
})

// .item files shaped like the live ones, in a made-up queue folder
const OLD = {
  'tools/first.item': '**First one.** *(M · behaviour)*\nQueued: 2026-10-27 12:00\nPinned: first\nConfirmed: the maintainer, 2026-10-27, "yes".\nBody of first.\n',
  'tools/second.item': '**Second one.**\nIt breaks. *(S · bug)* Fix it.\nPinned: after "First one."\n',
  'tools/last.item': '**Last one.** *(S · docs)* Words.\nPlaced: last\n',
  'bugs/untagged.item': '**Untagged.** Words.\n',
  'parked/tools/waiting.item': '**Waiting.** *(L · feature)* Words.\nParked: 2026-10-26 10:00 · a question\n',
  'parked/app/gone.item': '**Gone.** *(S · polish)* Words.\nParked: 2026-10-26 10:00 · cut: not needed\n',
  'done/tools/finished.item': '**Finished.** *(S · bug)* Words.\nDone: v1.2.3 (abcdef1)\n',
  'done/app/shipped.item': '**Shipped one.** *(S · bug)* Words.\nShipped: d389efd\n',
}
const oldRoot = (t, name, files = OLD) => {
  const root = tempDir(t, name)
  for (const [rel, body] of Object.entries(files)) put(root, rel, body)
  return root
}

test('convertAll: queued, parked (a cut too) and done .item files become pairs, with no .item left', (t) => {
  const root = oldRoot(t, 'item-convert')
  const got = convertAll(root)
  assert.equal(got.count, 8)
  assert.deepEqual(got.notes, ['untagged: no tag, made S · bug'])
  const at = (rel) => readItem(root, rel)
  assert.deepEqual([at('tools/first.json').title, at('tools/first.json').size, at('tools/first.json').kind], ['First one.', 'M', 'behaviour'])
  assert.deepEqual([at('tools/first.json').queued, at('tools/first.json').pinned], ['2026-10-27 12:00', true])
  assert.equal(at('tools/first.json').confirmed.length, 1)
  assert.equal(readFileSync(join(root, 'items/first.md'), 'utf8'), 'Body of first.\n')
  assert.deepEqual(at('tools/second.json').needs, ['first'])
  assert.equal(readFileSync(join(root, 'items/second.md'), 'utf8'), 'It breaks. Fix it.\n')
  assert.equal(at('later/tools/last.json').kind, 'docs')
  assert.deepEqual([at('bugs/untagged.json').size, at('bugs/untagged.json').kind], ['S', 'bug'])
  assert.equal(at('parked/tools/waiting.json').parked.why, 'a question')
  assert.equal(at('parked/app/gone.json').cut.why, 'not needed')
  assert.deepEqual(at('done/tools/finished.json').done, { sha: 'abcdef1', version: 'v1.2.3' })
  assert.deepEqual(at('done/app/shipped.json').done, { sha: 'd389efd' })
  const left = readdirSync(root, { recursive: true }).filter((n) => n.endsWith('.item'))
  assert.deepEqual(left, [])
  const all = readAll(root)
  assert.deepEqual([all.refused, all.orphans, all.items.length], [[], [], 8])
})

test('convertAll: one bad file (no bold title) writes no pair and leaves every .item', (t) => {
  const root = oldRoot(t, 'item-convert-bad', { ...OLD, 'tools/zz-big.item': 'no bold title here\n' })
  const got = convertAll(root)
  assert.equal(got.count, undefined)
  assert.equal(got.faults.length, 1)
  assert.ok(got.faults[0].includes('no bold title'), got.faults[0])
  const files = readdirSync(root, { recursive: true }).filter((n) => statSync(join(root, n)).isFile())
  assert.deepEqual(files.filter((n) => !n.endsWith('.item')), [])
  assert.equal(files.length, 9)
  const taken = oldRoot(t, 'item-convert-taken', { 'tools/a.item': '**A.** *(S · bug)* x\n', 'bugs/a.item': '**A.** *(S · bug)* y\n' })
  assert.ok(convertAll(taken).faults[0].includes('a pair has that id'))   // one id in two lanes: nothing written
  assert.equal(readdirSync(taken, { recursive: true }).filter((n) => n.endsWith('.json')).length, 0)
})

test('Retry alone round-trips through textOf and fromText', () => {
  const item = { ...simple, pinned: true, retry: 'its batch build made no commit for it', confirmed: [], waits: [], needs: [], steps: [] }
  const text = textOf(item, 'Body.\n')
  assert.match(text, /^Retry alone: its batch build made no commit for it$/m)
  const back = fromText('a-b', 'tools', text, TITLES)
  assert.ok(!isRefused(back), JSON.stringify(back))
  assert.equal(back.item.retry, 'its batch build made no commit for it')
  assert.ok(!back.md.includes('Retry alone'))
})

test('a need is an id or an id and a part number from 1', () => {
  const item = (needs) => checkItem({ id: 'a', title: 'A.', size: 'S', kind: 'feature', lane: 'tools', content: ['items/a.md'], needs }, 'tools/a.json')
  assert.ok(!isRefused(item(['x', 'x#5', 'x.y-1#12'])))
  for (const bad of ['x#05', 'x#0', 'x#', '#5', 'x#5#6']) assert.ok(isRefused(item([bad])), bad)
})
