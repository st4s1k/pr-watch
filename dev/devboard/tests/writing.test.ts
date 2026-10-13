// The board's words follow the writing standard (specs/writing-std.md; the maintainer, 2026-10-07: "you can apply
// those standards to the mods as well and skills, their outputs or displays"): no sentence over 25 words in what it
// draws in every state, its toasts, its status line, its questions and /progress; and the sentence check itself.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { Node } from '../hooks/layout.ts'
import { endQuestion } from '../hooks/prompts.ts'
import { text } from '../hooks/reader/words.ts'
import { statusLine } from '../hooks/status.ts'
import { STOP_QUESTION } from '../hooks/switches.ts'
import { toasts } from '../hooks/toasts.ts'
import { BY_YOU, EVERY, GATED, LONG, NO_NET, RUNNING, STUCK, WATCHED, WITH_ERRORS } from './fixtures.ts'
import { board, findAll, said } from './kit.tsx'
import { MOST, sentences, tooLong, words } from './sentences.ts'

const STATES = [...EVERY, WITH_ERRORS, BY_YOU, NO_NET, WATCHED, LONG, GATED, { ...RUNNING, stuck: STUCK }, { ...RUNNING, usage: null }]
const FOLDS = [{}, { sessions: true, log: true, errors: true, notify: true }, { watch: true, watchBugs: true, tools: true }]

// What a drawn board says: each line's own text (a row of runs, no box in it, so cards side by side stay apart), each
// run of text, and its buttons' labels
const isLine = (b: Node) => b.props?.flexDirection === 'row' && !(b.children || []).some((c) => typeof c !== 'string' && c.type === 'Box')
const drawn = (tree: Node) => [...findAll(tree, 'Box').filter(isLine).map(said), ...findAll(tree, 'Text').map(said),
  ...findAll(tree, 'Button').map((b) => String(b.props?.label))]

test('the check: a 26-word sentence is too long, a 25-word one is not; a colon or a semicolon does not end one', () => {
  const of = (n: number) => Array.from({ length: n }, (_, i) => 'word' + i).join(' ') + '.'
  expect(words(of(MOST))).toBe(25)
  expect(tooLong(of(25))).toEqual([])
  expect(tooLong(of(26))).toEqual([of(26)])
  expect(tooLong(of(26).replace('word6 ', 'word6: ').replace('word9 ', 'word9; '))).toHaveLength(1)
  expect(tooLong(of(13) + ' ' + of(13))).toEqual([])
  expect(sentences('Stopped at 18:03. Nothing runs until you press Start? Yes!')).toEqual(['Stopped at 18:03.', 'Nothing runs until you press Start?', 'Yes!'])
  expect(sentences('v1.72.3 failed · 1 bug item queued   41 min · 11:46')).toEqual(['v1.72.3 failed', '1 bug item queued', '41 min', '11:46'])
  expect(words('41 min · 11:46 – 12:00 → done')).toBe(5)
  expect(tooLong('See "' + of(30) + '" and `' + of(30) + '` at https://example.test/' + 'a/'.repeat(30) + ' now.')).toEqual([])
})

test('the drawn text is checked: a 30-word title on the In flight card is found, side-by-side cards stay apart', () => {
  const title = Array.from({ length: 30 }, (_, i) => 'word' + i).join(' ')
  expect(drawn(board({ ...RUNNING, flight: { ...RUNNING.flight!, item: title } }, 1000)).flatMap(tooLong)).toContain(title)
  expect(drawn(board(RUNNING, 140)).filter((l) => l.includes('IN FLIGHT') && l.includes('TESTS JOB'))).toEqual([])
})

// 1000 columns: nothing cut with "…", so a long sentence shows whole. One test per width, as the fit tests: all four
// in one ran past its 5 s on a loaded Mac
for (const cols of [60, 80, 140, 1000]) {
  test('every line the board draws, in every state, at ' + cols + ' columns, folds open and shut: no sentence over 25 words', () => {
    for (const d of [...STATES, null]) for (const ui of FOLDS) expect(drawn(board(d, cols, ui)).flatMap(tooLong)).toEqual([])
  })
}

test('the toasts, the status line, /progress and the questions: no sentence over 25 words', () => {
  for (const d of STATES) {
    expect([...toasts(d).map((n) => n.text), statusLine(d), ...text(d, 'today')].flatMap(tooLong)).toEqual([])
    for (const s of d.sessions?.runner || []) expect(tooLong(endQuestion(s))).toEqual([])
  }
  expect(tooLong(STOP_QUESTION)).toEqual([])
})

test('the board names no file it does not read: progress.py is not its reader since 2026-10-07', () => {
  for (const d of [...STATES, null]) expect(drawn(board(d, 140)).filter((l) => l.includes('progress.py'))).toEqual([])
  expect(drawn(board({ ...RUNNING, bugs: null, tests_job: null }, 140))).toContain('Not read yet.')
})
