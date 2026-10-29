// The board's words follow the writing standard (specs/writing-std.md; the maintainer, 2026-10-07: "you can apply
// those standards to the mods as well and skills, their outputs or displays"): no sentence over 25 words in what it
// draws in every state, its toasts, its status line, its questions and /progress; and the sentence check itself.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { text } from '../hooks/reader/words.ts'
import { BY_YOU, EVERY, GATED, LONG, NO_NET, RUNNING, STUCK, WATCHED, WITH_ERRORS } from './fixtures.ts'
import { MOST, sentences, tooLong, words } from './sentences.ts'

const STATES = [...EVERY, WITH_ERRORS, BY_YOU, NO_NET, WATCHED, LONG, GATED, { ...RUNNING, stuck: STUCK }, { ...RUNNING, usage: null }]
const FOLDS = [{}, { sessions: true, log: true, errors: true, notify: true }, { watch: true, watchBugs: true, tools: true }]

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
