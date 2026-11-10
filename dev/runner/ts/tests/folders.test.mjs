// Where the tools find the clone and its work folders (world.mjs's folders()): from where the tools are, never from one
// Mac's folders (the maintainer, 2026-10-13: "I want to be able to continue development from any github host or
// machine"). The tools root is the clone's dev/, the clone its parent, and every work folder work(<name>), together in
// pr-watch-work beside the clone ("yes group them"), unless PR_WATCH_WORK names another place. A clone named anything,
// anywhere: temp folders only. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, realpathSync, symlinkSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { folders, ownEnv } from '../world.mjs'
import { tempDir } from './tempdir.mjs'

const T = fileURLToPath(new URL('../../..', import.meta.url)).replace(/\/$/, '')   // the tools root: the clone's dev/

test("the tools root is this clone's dev/, the clone its parent, the work folders together beside the clone", () => {
  const f = folders({ HOME: '/h' })
  assert.deepEqual([f.t, f.repo, f.s], [T, dirname(T), join(T, 'state')])
  const beside = join(dirname(dirname(T)), 'pr-watch-work')
  assert.equal(f.w, existsSync(beside) ? realpathSync(beside) : beside)
  assert.equal(f.dev, join(f.w, 'dev'))
})

test('a clone anywhere, by any name: its work folders beside it; the bug runner has its own; PR_WATCH_WORK another place', (it) => {
  const top = realpathSync(tempDir(it, 'folders'))
  const clone = join(top, 'src', 'prw')
  mkdirSync(clone, { recursive: true })
  const work = join(top, 'src', 'pr-watch-work')
  const f = folders({ HOME: '/h', PR_WATCH_TOOLS: join(clone, 'dev') })
  assert.deepEqual([f.t, f.repo, f.w, f.dev, f.fix, f.test, f.work('ship')], [join(clone, 'dev'), clone, work, join(work, 'dev'),
    join(work, 'fix'), join(work, 'test'), join(work, 'ship')])
  const bugs = folders({ HOME: '/h', PR_WATCH_TOOLS: join(clone, 'dev'), LANE: 'bugs' })
  assert.deepEqual([bugs.dev, bugs.fix], [join(work, 'bugs'), join(work, 'bugfix')])
  const other = join(top, 'elsewhere')
  assert.equal(folders({ HOME: '/h', PR_WATCH_TOOLS: join(clone, 'dev'), PR_WATCH_WORK: other }).work('ship'), join(other, 'ship'))
  mkdirSync(join(top, 'src', 'pr-watch-work.noindex'))             // setup.sh's link: the real folder, always
  symlinkSync(join(top, 'src', 'pr-watch-work.noindex'), work)
  assert.equal(folders({ HOME: '/h', PR_WATCH_TOOLS: join(clone, 'dev') }).dev, join(top, 'src', 'pr-watch-work.noindex', 'dev'))
})

test("the second Refactor builder has its own folders and tag, the Refactor lane's stop and pauses; ownEnv drops BUILDER", () => {
  const one = folders({ HOME: '/h', LANE: 'refactor' })
  const two = folders({ HOME: '/h', LANE: 'refactor', BUILDER: '2' })
  assert.deepEqual([two.dev, two.fix, two.marks, two.tag, two.stop, two.pauses, two.builder],
    [join(two.w, 'refactor-2'), join(two.w, 'refactor-2-fix'), 'refactor2', '[refactor 2] ', one.stop, one.pauses, '2'])
  assert.deepEqual([one.dev, one.marks, one.tag, one.builder], [join(one.w, 'refactor'), 'refactor', '[refactor] ', '1'])
  process.env.BUILDER = '2'
  try {
    assert.equal('BUILDER' in ownEnv({}), false)
  } finally {
    delete process.env.BUILDER
  }
})

test("a runner's cargo builds with no incremental files, as CI builds do", () => {
  assert.equal(ownEnv({}).CARGO_INCREMENTAL, '0')
  assert.equal(ownEnv({ CARGO_INCREMENTAL: '1' }).CARGO_INCREMENTAL, '1')   // a caller's own word wins
})
