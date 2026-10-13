// A git folder's index.lock read and removed for real (runner/ts/gitlock.mjs), in a temp repo and its worktree: none,
// its age, held while a git works in the folder or a process has it open, free once they end, removed. What the tests
// job does with it: checkout.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { closeSync, existsSync, mkdtempSync, openSync, rmSync, utimesSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, test } from 'node:test'
import { indexLock, unlock } from '../gitlock.mjs'

const home = mkdtempSync(join(tmpdir(), 'gitlock.'))
after(() => rmSync(home, { recursive: true, force: true }))
const repo = join(home, 'pr-watch')
const tree = join(home, 'pr-watch-test')
const git = (folder, ...args) => spawnSync('git', ['-C', folder, '-c', 'user.name=t', '-c', 'user.email=t@t',
  '-c', 'commit.gpgsign=false', ...args], { encoding: 'utf8' })
git(home, 'init', '-q', '-b', 'main', repo)
git(repo, 'commit', '-q', '--allow-empty', '-m', 'one')
git(repo, 'worktree', 'add', '-q', '--detach', tree)
const LOCK = join(repo, '.git', 'worktrees', 'pr-watch-test', 'index.lock')   // a worktree's lock is in its main repo

// <folder>'s lock made <minutes> ago
function lockFor(minutes) {
  writeFileSync(LOCK, '')
  const at = (Date.now() - minutes * 60000) / 1000
  utimesSync(LOCK, at, at)
}

test('no lock: none', () => {
  assert.equal(indexLock(tree), null)
})

test("a worktree's lock: its minutes, no git holds it; removed", () => {
  lockFor(34)
  assert.deepEqual(indexLock(tree), { minutes: 34, held: false })
  unlock(tree)
  assert.equal(existsSync(LOCK), false)
  unlock(tree)                                      // gone already: nothing to do
})

test('a git that works in the folder holds it; once it ends, it does not', async (it) => {
  lockFor(34)
  const reader = spawn('git', ['cat-file', '--batch'], { cwd: tree })   // waits for what it is asked: a git at work
  it.after(() => reader.kill())                     // ended also when the test fails
  await new Promise((ready) => {                    // it answered: it runs as git in the folder
    reader.stdout.once('data', ready)
    reader.stdin.write('HEAD\n')
  })
  assert.deepEqual(indexLock(tree), { minutes: 34, held: true })
  reader.stdin.end()
  await new Promise((ended) => reader.once('exit', ended))
  assert.deepEqual(indexLock(tree), { minutes: 34, held: false })
  unlock(tree)
})

test('a process that has the lock open holds it; once closed, it does not', () => {
  lockFor(34)
  const fd = openSync(LOCK, 'r')                    // this test's own process has it open
  assert.deepEqual(indexLock(tree), { minutes: 34, held: true })
  closeSync(fd)
  assert.deepEqual(indexLock(tree), { minutes: 34, held: false })
  unlock(tree)
})
