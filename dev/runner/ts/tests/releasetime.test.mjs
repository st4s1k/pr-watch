// The files a release would give users, read from git (runner/ts/releasetime.mjs shippedSince) in a made-up repo with a
// stand-in releasefiles.py: those changed since the newest tag and kept by `shipped`; all of them when python cannot say.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { releaseClock } from '../releasetime.mjs'

const git = (repo, ...args) => spawnSync('git', ['-C', repo, '-c', 'user.name=t', '-c', 'user.email=t@t', ...args], { encoding: 'utf8' })
const put = (repo, path, text) => {
  mkdirSync(dirname(join(repo, path)), { recursive: true })
  writeFileSync(join(repo, path), text)
}
const world = (check) => {
  const repo = mkdtempSync(join(tmpdir(), 'releasetime.'))
  git(repo, 'init', '-q')
  put(repo, 'dashboard/a.js', '1')
  put(repo, 'dev/a.ts', '1')
  if (check) put(repo, 'bin/updates/releasefiles.py', 'def shipped(path):\n    return path.startswith("dashboard/")\n')
  git(repo, 'add', '-A')
  git(repo, 'commit', '-qm', 'first')
  git(repo, 'tag', 'v1.0.0')
  return repo
}
const change = (repo, ...paths) => {
  for (const p of paths) put(repo, p, 'changed')
  git(repo, 'add', '-A')
  git(repo, 'commit', '-qm', 'next')
}

test('only dev/ changed since the newest tag: no file; an app file too: just that one', () => {
  const repo = world(true)
  try {
    change(repo, 'dev/a.ts')
    assert.deepEqual(releaseClock(repo).shippedSince('HEAD'), [])
    change(repo, 'dashboard/a.js')
    assert.deepEqual(releaseClock(repo).shippedSince('HEAD'), ['dashboard/a.js'])
  } finally {
    rmSync(repo, { recursive: true, force: true })
  }
})

test('a repo whose releasefiles.py cannot say: every changed file counts, no release is lost', () => {
  const repo = world(false)
  try {
    change(repo, 'dev/a.ts')
    assert.deepEqual(releaseClock(repo).shippedSince('HEAD'), ['dev/a.ts'])
  } finally {
    rmSync(repo, { recursive: true, force: true })
  }
})
