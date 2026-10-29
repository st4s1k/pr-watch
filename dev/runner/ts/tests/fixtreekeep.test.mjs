// The ship's fixTree (runner/ts/shipworld.mjs): a fix folder with uncommitted work (a doctor's) is kept on a stopped/
// branch before the ship puts it at the commit. Made-up repo in a temp folder. Run:
//   node --test runner/ts/tests/fixtreekeep.test.mjs
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { shipWorld } from '../shipworld.mjs'

const sh = (dir, ...a) => execFileSync('git', ['-C', dir, '-c', 'user.name=t', '-c', 'user.email=t@t', ...a], { encoding: 'utf8' }).trim()

test('a dirty fix folder is kept on a branch, then put at the commit', () => {
  const root = mkdtempSync(join(tmpdir(), 'fixtree-'))
  const repo = join(root, 'repo'), fix = join(root, 'fix')
  execFileSync('git', ['init', '-q', '-b', 'main', repo])
  writeFileSync(join(repo, 'f.txt'), 'base\n')
  sh(repo, 'add', '-A'); sh(repo, 'commit', '-q', '-m', 'base')
  const sha = sh(repo, 'rev-parse', 'HEAD')
  sh(repo, 'worktree', 'add', '-q', '--detach', fix, sha)
  writeFileSync(join(fix, 'f.txt'), 'doctor work\n')
  const f = { repo, fix, t: root, s: root, lane: '', tag: '', log: join(root, 'queue.log'), work: (n) => join(root, n) }
  assert.equal(shipWorld(f).fixTree(sha), true)
  assert.equal(sh(fix, 'status', '--porcelain'), '')
  const branch = sh(repo, 'branch', '--list', 'stopped/fix-*', '--format=%(refname:short)')
  assert.match(branch, /^stopped\/fix-/)
  assert.equal(sh(repo, 'show', `${branch}:f.txt`), 'doctor work')
  rmSync(root, { recursive: true, force: true })
})
