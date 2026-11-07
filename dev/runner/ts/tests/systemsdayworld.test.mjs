// The three systems' daily run's world for real (runner/ts/systemsdayworld.mjs), in temp git repos and a fake
// run-queue.sh: origin/main's head fetched; the head the last run kept in state/.systems-day; the files changed since it
// (all of the Rust files when none is kept, or the kept one is gone); the item put through queue-add in the Refactor lane, with --force.
// The run on the github.com copy is systemsworld.mjs's: no test pushes or runs gh.
//   node --no-warnings --test runner/ts/tests/systemsdayworld.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { fixItem } from '../systemsday.ts'
import { systemsDayWorld } from '../systemsdayworld.mjs'

const git = (folder, ...args) => {
  const ran = spawnSync('git', ['-C', folder, '-c', 'user.name=t', '-c', 'user.email=t@t', '-c', 'commit.gpgsign=false', ...args],
    { encoding: 'utf8' })
  assert.equal(ran.status, 0, `git ${args.join(' ')}: ${ran.stderr}`)
  return ran.stdout.trim()
}

// A bare origin, a clone of it that pushes (commit(files) → the new sha), and the folders the runner has
function setup(t) {
  const dir = mkdtempSync(join(tmpdir(), 'sysday-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const origin = join(dir, 'origin.git')
  git(dir, 'init', '-q', '--bare', '-b', 'main', origin)
  const make = (name) => {
    const repo = join(dir, name)
    mkdirSync(repo)
    git(repo, 'init', '-q', '-b', 'main')
    git(repo, 'remote', 'add', 'origin', origin)
    return repo
  }
  const commit = (repo) => (files) => {
    for (const [path, text] of Object.entries(files)) {
      mkdirSync(dirname(join(repo, path)), { recursive: true })
      writeFileSync(join(repo, path), text)
    }
    git(repo, 'add', '-A')
    git(repo, 'commit', '-q', '-m', 'x')
    git(repo, 'push', '-q', 'origin', 'HEAD:main')
    return git(repo, 'rev-parse', 'HEAD')
  }
  const repo = make('repo')
  const tools = join(dir, 'tools')
  mkdirSync(join(tools, 'state'), { recursive: true })
  const f = { t: tools, s: join(tools, 'state'), log: join(tools, 'state', 'queue.log'), tag: '[refactor] ', repo }
  return { dir, f, commit: commit(repo), other: () => commit(make('other')) }
}

test("head: origin/main, fetched first, though the clone's own branch never moved", (t) => {
  const k = setup(t)
  const first = k.commit({ 'crates/a.rs': '1' })
  const w = systemsDayWorld(k.f)
  assert.equal(w.head(), first)
  const other = join(k.dir, 'pusher')
  git(k.dir, 'clone', '-q', join(k.dir, 'origin.git'), other)
  writeFileSync(join(other, 'crates', 'b.rs'), '2')
  git(other, 'add', '-A')
  git(other, 'commit', '-q', '-m', 'y')
  git(other, 'push', '-q', 'origin', 'HEAD:main')
  assert.equal(w.head(), git(other, 'rev-parse', 'HEAD'))
})

test('head: no origin/main to read (no remote branch yet) is the empty word, never a throw', (t) => {
  const k = setup(t)
  assert.equal(systemsDayWorld(k.f).head(), '')
})

test('seen and see: the head is kept in state/.systems-day, one line; none kept is the empty word', (t) => {
  const k = setup(t)
  const w = systemsDayWorld(k.f)
  assert.equal(w.seen(), '')
  w.see('a1b2c3d4e5f6')
  assert.equal(readFileSync(join(k.f.s, '.systems-day'), 'utf8'), 'a1b2c3d4e5f6\n')
  assert.equal(systemsDayWorld(k.f).seen(), 'a1b2c3d4e5f6')
})

test('changed: with no head kept, every Rust file at the sha, and no other', (t) => {
  const k = setup(t)
  k.commit({ 'crates/a.rs': '1', 'bin/x.py': 'x' })
  const head = k.commit({ 'crates/prw/b.rs': '2', 'dev/y.ts': 'y' })
  assert.deepEqual(systemsDayWorld(k.f).changed(head), ['crates/a.rs', 'crates/prw/b.rs'])
})

test('changed: with a head kept, the files changed since it, whatever their folder', (t) => {
  const k = setup(t)
  const first = k.commit({ 'crates/a.rs': '1' })
  k.commit({ 'bin/y.py': 'y' })
  const head = k.commit({ 'crates/b.rs': '2' })
  const w = systemsDayWorld(k.f)
  w.see(first)
  assert.deepEqual(w.changed(head), ['bin/y.py', 'crates/b.rs'])
  w.see(head)
  assert.deepEqual(w.changed(head), [])
})

test('changed: a kept head that git no longer has counts as none kept', (t) => {
  const k = setup(t)
  const head = k.commit({ 'crates/a.rs': '1', 'bin/x.py': 'x' })
  const w = systemsDayWorld(k.f)
  w.see('0123456789abcdef0123456789abcdef01234567')
  assert.deepEqual(w.changed(head), ['crates/a.rs'])
})

test('systemsLog: sessions/systems-<sha7>.log in the tools folder, where the ship wrote it before', (t) => {
  const k = setup(t)
  assert.equal(systemsDayWorld(k.f).systemsLog('a1b2c3d4e5f6'), join(k.f.t, 'sessions', 'systems-a1b2c3d.log'))
})

test('add: the item file in sessions/, then queue-add on it in the Refactor lane with --force; its first word back', (t) => {
  const k = setup(t)
  const calls = join(k.dir, 'calls')
  const script = join(k.f.t, 'run-queue.sh')
  writeFileSync(script, `#!/bin/sh\necho "$@" >> '${calls}'\ncat "$3" > '${calls}.item'\necho "bugs place 1 of 1: after (top), before (end)"\n`)
  chmodSync(script, 0o755)
  const item = fixItem('windows', 'a1b2c3d4e5f6a7b8', '/x/systems-a1b2c3d.log', '2026-10-30 04:12')
  const took = systemsDayWorld(k.f).add(item, 'bugs')
  assert.deepEqual(took, { ok: true, said: 'bugs place 1 of 1: after (top), before (end)' })
  const file = join(k.f.t, 'sessions', 'systems-windows-a1b2c3d.item')
  assert.equal(readFileSync(calls, 'utf8'), `queue-add systems-windows-a1b2c3d ${file} --lane bugs --force\n`)
  assert.equal(readFileSync(`${calls}.item`, 'utf8'), item.text)
})

test('add: queue-add refusing is not ok, and says why', (t) => {
  const k = setup(t)
  const script = join(k.f.t, 'run-queue.sh')
  writeFileSync(script, '#!/bin/sh\necho "not queued: already queued as x" >&2\nexit 1\n')
  chmodSync(script, 0o755)
  const took = systemsDayWorld(k.f).add(fixItem('linux', 'a1b2c3d4e5f6a7b8', '/x/l.log', '2026-10-30 04:12'), 'bugs')
  assert.deepEqual(took, { ok: false, said: 'not queued: already queued as x' })
})
