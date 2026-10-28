// A git answer kept while its repo has not moved: HEAD and the refs folders are the stamp.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { keptGit } from '../hooks/reader/gitkept.ts'
import { fakeIo } from './world.ts'

const MIN = 60000
const NOON = new Date(2026, 9, 28, 12, 0)

// A repo of its own per test (the kept answers are the module's): a .git folder with a HEAD of a fixed time, `code` what
// git answers
function world(repo: string, opts: { mtimes?: Record<string, number>; now?: Date; code?: number; files?: Record<string, string> } = {}) {
  const io = fakeIo({ files: { [repo + '/.git/HEAD']: 'ref: refs/heads/main\n', ...opts.files }, mtimes: { [repo + '/.git/HEAD']: 1, ...opts.mtimes }, now: opts.now ?? NOON, runs: () => 'answer' })
  const run = io.run
  io.run = async (argv) => ({ ...(await run(argv)), code: opts.code ?? 0 })
  return io
}
const git = (repo: string, ...rest: string[]) => ['git', '-C', repo, ...rest]
const gits = (io: ReturnType<typeof world>) => io.ran.filter((a) => a[0] === 'git').length

test('a second read with the same stamp runs no git', async () => {
  const repo = '/kept/same'
  const first = world(repo)
  expect((await keptGit(first).run(git(repo, 'log', '-1'))).out).toBe('answer')
  const second = world(repo)
  expect((await keptGit(second).run(git(repo, 'log', '-1'))).out).toBe('answer')
  expect([gits(first), gits(second)]).toEqual([1, 0])
})

test("HEAD's time changed: git runs again", async () => {
  const repo = '/kept/head'
  await keptGit(world(repo)).run(git(repo, 'log', '-1'))
  const moved = world(repo, { mtimes: { [repo + '/.git/HEAD']: 1234 } })
  await keptGit(moved).run(git(repo, 'log', '-1'))
  expect(gits(moved)).toBe(1)
})

test('git fetch always runs', async () => {
  const repo = '/kept/fetch'
  await keptGit(world(repo)).run(git(repo, 'fetch', '-q'))
  const again = world(repo)
  await keptGit(again).run(git(repo, 'fetch', '-q'))
  expect(gits(again)).toBe(1)
})

test('an answer with code 1 is not kept', async () => {
  const repo = '/kept/fail'
  await keptGit(world(repo, { code: 1 })).run(git(repo, 'log', '-1'))
  const again = world(repo, { code: 1 })
  await keptGit(again).run(git(repo, 'log', '-1'))
  expect(gits(again)).toBe(1)
})

test('11 minutes later it runs again, 9 minutes later it does not', async () => {
  const repo = '/kept/late'
  await keptGit(world(repo)).run(git(repo, 'log', '-1'))
  const soon = world(repo, { now: new Date(NOON.getTime() + 9 * MIN) })
  await keptGit(soon).run(git(repo, 'log', '-1'))
  const later = world(repo, { now: new Date(NOON.getTime() + 11 * MIN) })
  await keptGit(later).run(git(repo, 'log', '-1'))
  expect([gits(soon), gits(later)]).toEqual([0, 1])
})

test("a worktree's stamp is its own HEAD and the common packed refs", async () => {
  const repo = '/kept/tree'
  const files = { [repo + '/.git']: 'gitdir: /kept/main/.git/worktrees/t\n', '/kept/main/.git/worktrees/t/HEAD': 'x', '/kept/main/.git/worktrees/t/commondir': '../..\n' }
  const asked = git(repo + '/dev', 'log', '-1')
  await keptGit(fakeIo({ files, runs: () => 'answer' })).run(asked)
  const same = fakeIo({ files, runs: () => 'answer' })
  await keptGit(same).run(asked)
  const moved = fakeIo({ files: { ...files, '/kept/main/.git/packed-refs': 'sha refs/heads/x\n' }, runs: () => 'answer' })
  await keptGit(moved).run(asked)
  expect([same.ran.length, moved.ran.length]).toEqual([0, 1])
})
