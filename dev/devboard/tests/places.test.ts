// Where the board runs: a pr-watch clone and any folder under it, found from the session's folder; never a worktree of
// it (a build folder), another repo, or a session nobody types in.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { toolsOf, type KindOf } from '../hooks/places.ts'
import { RUNNING } from './fixtures.ts'
test('a clone anywhere: its place comes from the folder, not from one Mac', async () => {
  const other = '/Volumes/disk/src/prw'
  const elsewhere: KindOf = async (path) => ({ [other + '/.git']: 'dir', [other + '/dev/run-queue.sh']: 'file' } as const)[path] ?? null
  expect(await toolsOf(elsewhere, other + '/dev/runner')).toBe(other + '/dev')
})
