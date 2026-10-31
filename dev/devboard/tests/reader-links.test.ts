// Where the board's links go, as the reader finds it: pr-watch's web address from its origin (a queue item's spec link is made
// by the window itself, board-window/src/reader/queue.rs). Nothing real is read: a made-up world (world.ts).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { read } from '../hooks/reader/progress.ts'
import { fakeIo } from './world.ts'

test("the board's read has pr-watch's web address, from its origin; none when it has no origin", async () => {
  const world = (origin: string) => fakeIo({
    runs: (argv) => (argv.includes('get-url') && argv.includes('origin') ? origin + '\n' : undefined) })
  expect((await read(world('git@github.example.com:owner/pr-watch.git'), { json: true, peek: true })).data.web)
    .toBe('https://github.example.com/owner/pr-watch')
  expect((await read(world(''), { json: true, peek: true })).data.web).toBe('')
})
