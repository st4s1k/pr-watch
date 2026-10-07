// A merged PR told to the session (merges.ts): what counts as a merge, and the notice that reaches Claude
import { expect, test } from 'claude-code/testing'
import { merges } from '../hooks/merges.ts'
import type { BoardData } from '../hooks/model.ts'
import { BOARD, FIXTURE, opened, settle, stubs } from './kit.ts'

const NOTICE = 'PR #353 in acme-platform (ABC-101: Add optional revision to InvoiceIssued) is merged into main. ABC-103 waited for it.'
const merged = (data: BoardData, n: number): BoardData =>
  ({ ...data, subtasks: data.subtasks.map((s) => ({ ...s, prs: s.prs.map((p) => (p.number === n ? { ...p, state: 'MERGED' } : p)) })) })

test('a merge is a PR seen open that is merged now; the first read only learns what is open', () => {
  const first = merges(new Set(), merged(BOARD, 353))
  expect(first.said).toEqual([])                                // merged before anything was seen: old news
  const open = merges(new Set(), BOARD).open
  expect(open.has('https://github.example/acme/acme-platform/pull/353')).toBe(true)
  const then = merges(open, merged(BOARD, 353))
  expect(then.said).toEqual([NOTICE])
  expect(then.open.has('https://github.example/acme/acme-platform/pull/353')).toBe(false)
  expect(merges(then.open, merged(BOARD, 353)).said).toEqual([])                 // told once
  expect(merges(open, { ok: false, why: 'no' }).open).toEqual(open)              // a failed read forgets nothing
})

test('a PR merged between two reads goes to Claude as the plugin\'s message, once', async ($, on) => {
  const { calls, clock, world } = stubs(on)
  const ui = await opened($)
  await clock.advance(2000)
  expect(calls.prompts).toEqual([])
  world.fake = FIXTURE.with({ prs: { ...FIXTURE.f.prs!, 'feature/ABC-101': { ...FIXTURE.f.prs!['feature/ABC-101']!, state: 'MERGED' } } })
  await ui.press({ key: 'refresh' })
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts).toEqual([NOTICE])
  await ui.press({ key: 'refresh' })
  await clock.advance(2000)
  expect(calls.prompts).toEqual([NOTICE])
})
