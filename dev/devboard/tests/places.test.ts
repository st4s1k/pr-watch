// Where the board runs: a pr-watch clone and any folder under it, found from the session's folder; never a worktree of
// it (a build folder), another repo, or a session nobody types in.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { toolsOf, type KindOf } from '../hooks/places.ts'
import { RUNNING } from './fixtures.ts'
import { CLONE, TOOLS, WORK, WS, start, stubs } from './kit.tsx'

// A made-up disk: the clone (its .git a folder) and a work folder, a worktree of it (its .git a file)
const DISK: Record<string, 'file' | 'dir'> = { [CLONE + '/.git']: 'dir', [CLONE + '/dev/run-queue.sh']: 'file',
  [WORK + '/dev/.git']: 'file', [WORK + '/dev/dev/run-queue.sh']: 'file' }
const kind: KindOf = async (path) => DISK[path] ?? null

test('the clone, with or without a trailing /, and any folder under it, its dev/ too', async () => {
  for (const folder of ['', '/', '/bin', '/dev', '/dev/runner', '/dev/devboard/hooks/']) {
    expect([folder, await toolsOf(kind, CLONE + folder)]).toEqual([folder, TOOLS])
  }
})

test('a clone anywhere: its place comes from the folder, not from one Mac', async () => {
  const other = '/Volumes/disk/src/prw'
  const elsewhere: KindOf = async (path) => ({ [other + '/.git']: 'dir', [other + '/dev/run-queue.sh']: 'file' } as const)[path] ?? null
  expect(await toolsOf(elsewhere, other + '/dev/runner')).toBe(other + '/dev')
})

test('a worktree of the clone, a folder above it, another repo or no folder stay out', async () => {
  for (const folder of [WORK + '/dev', WORK + '/dev/bin', WORK, WS, WS + '/service-orders', '/', '']) {
    expect([folder, await toolsOf(kind, folder)]).toEqual([folder, ''])
  }
})

test('/devboard is added only in an interactive session there: not in another repo or a build folder', async ($, on) => {
  const { calls } = stubs(on, [RUNNING])
  await start($, WS + '/service-orders')
  await start($, WORK + '/dev')
  await start($, WORK + '/tools/dev/runner')
  await start($, CLONE, false)
  await start($, CLONE + '/bin', false)
  expect(calls.registered).toEqual([])
  await start($, CLONE + '/bin')
  expect(calls.registered).toEqual(['devboard', 'progress'])
})

for (const folder of ['/dev/', '/dev/runner']) {
  test('/devboard is added in a session whose folder is the clone' + folder, async ($, on) => {
    const { calls } = stubs(on, [RUNNING])
    await start($, CLONE + folder)
    expect(calls.registered).toEqual(['devboard', 'progress'])
  })
}

test('/devboard stays where the session started in the clone, whatever folder a cd left it in', async ($, on) => {
  // a reload starts the board again: from the folder a shell cd had left the dev session in, it said "devboard runs
  // only in a pr-watch clone" (2026-10-15)
  const { calls } = stubs(on, [RUNNING], { root: CLONE })
  await start($, '/private/tmp/scratch')
  expect(calls.registered).toEqual(['devboard', 'progress'])
})
