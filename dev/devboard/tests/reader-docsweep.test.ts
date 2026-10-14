// The daily docs sweep on the board (reader/docsweep.ts, state/docsweep.json): when it looked and how many pages it
// queued a fix for; nothing before the first sweep or with a record it cannot read. Nothing real is read: a made-up
// world (world.ts).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { docsSweep } from '../hooks/reader/docsweep.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { fakeIo, STATE } from './world.ts'

const swept = (record: string | undefined) => {
  const io = fakeIo({ files: record === undefined ? {} : { [STATE + '/docsweep.json']: record } })
  return docsSweep(io, filesOf(io))
}

test('a sweep: when it began and how many pages it queued', async () => {
  const record = { at: '2026-10-07T07:10:00', queued: ['README.md', 'docs/using/cards/README.md'], waiting: ['docs/x.md'] }
  const docs = await swept(JSON.stringify(record))
  expect(docs?.queued).toBe(2)
  expect(docs?.when).toBe('07:10')
})

test('a sweep still running has queued nothing yet', async () => {
  expect((await swept(JSON.stringify({ at: '2026-10-07T07:10:00', drifts: [] })))?.queued).toBe(0)
})

test('no sweep yet, or a record it cannot read: nothing', async () => {
  expect(await swept(undefined)).toBeNull()
  expect(await swept('{not json')).toBeNull()
  expect(await swept(JSON.stringify({ queued: ['README.md'] }))).toBeNull()
})
