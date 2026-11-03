// The lock on origin (runner/ts/originlock.ts) for real (originlockworld.mjs): one bare origin in a temp folder, a
// clone and a state folder for each of two Macs (mac-a, mac-b), and a clock each test moves. One Mac takes it and
// builds, the other waits and says who holds it; a lock 31 min old is taken, one 29 min old is not; Stop lets it go;
// the renewal every 5 min while a runner runs, none in between, and the lock let go once no runner runs; a renewal
// that does not reach origin keeps the lock and starts no new build until one does. The build loops' wait:
// buildloop.test.mjs, toolsloop.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, renameSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { after, beforeEach, test } from 'node:test'
import { keepLock, letGo, take, utc } from '../originlock.ts'
import { originLockWorld, REF, thisHost } from '../originlockworld.mjs'

const home = mkdtempSync(join(tmpdir(), 'originlock.'))
after(() => rmSync(home, { recursive: true, force: true }))
const origin = join(home, 'origin.git')
const git = (folder, ...args) => spawnSync('git', ['-C', folder, '-c', 'user.name=t', '-c', 'user.email=t@t',
  '-c', 'commit.gpgsign=false', ...args], { encoding: 'utf8' })
const NOW = Math.floor(new Date(2026, 9, 13, 10, 0).getTime() / 1000)

// A Mac: its clone of origin, its state folder, its clock (w.clock, seconds since 1970)
function mac(host) {
  const repo = join(home, host)
  const s = join(home, host + '-state')
  mkdirSync(s)
  git(home, 'clone', '-q', origin, repo)
  const w = originLockWorld({ repo, s }, host)
  w.clock = NOW
  w.now = () => w.clock
  return w
}

let a, b
beforeEach(() => {
  for (const name of ['origin.git', 'mac-a', 'mac-a-state', 'mac-b', 'mac-b-state']) rmSync(join(home, name), { recursive: true, force: true })
  git(home, 'init', '-q', '--bare', '-b', 'main', origin)
  a = mac('mac-a')
  b = mac('mac-b')
})

const onOrigin = () => git(origin, 'log', '-1', '--format=%s', REF).stdout.trim()   // the lock's message, '' with none

// A lock of <host> on origin, renewed <minutes> ago
function lockOf(host, minutes) {
  const at = NOW - minutes * 60
  const env = { ...process.env, GIT_COMMITTER_DATE: `${at} +0000`, GIT_AUTHOR_DATE: `${at} +0000` }
  const tree = git(origin, 'mktree').stdout.trim()
  const made = spawnSync('git', ['-C', origin, '-c', 'user.name=t', '-c', 'user.email=t@t', 'commit-tree', tree, '-m',
    `${host} ${utc(at)}`], { encoding: 'utf8', env }).stdout.trim()
  git(origin, 'update-ref', REF, made)
}

test('two Macs on one origin: the first takes it and builds, the other waits and says who holds it', () => {
  assert.equal(take(a), '')
  assert.equal(onOrigin(), `mac-a ${utc(NOW)}`)
  assert.deepEqual(a.state(), { host: 'mac-a', since: utc(NOW), mine: true, renewed: NOW, offline: false })
  const why = take(b)
  assert.match(why, /^another Mac runs the builds: mac-a since \d\d:\d\d$/)
  assert.equal(b.state().mine, false)
  assert.equal(onOrigin(), `mac-a ${utc(NOW)}`)       // not taken from it
  assert.equal(take(a), '')                           // its own: asked again, still its
})

test('a lock not renewed for 31 min is taken; one 29 min old is not', () => {
  lockOf('mac-a', 29)
  assert.match(take(b), /^another Mac runs the builds: mac-a/)
  lockOf('mac-a', 31)
  assert.equal(take(b), '')
  assert.equal(onOrigin(), `mac-b ${utc(NOW)}`)
  assert.match(take(a), /^another Mac runs the builds: mac-b/)
})

test('Stop lets it go: gone from origin and from state, and the other Mac takes it', () => {
  take(a)
  letGo(a)
  assert.equal(onOrigin(), '')
  assert.equal(a.state(), null)
  assert.equal(take(b), '')
  letGo(a)                                            // another Mac's: left
  assert.equal(onOrigin(), `mac-b ${utc(NOW)}`)
})

test('renewed every 5 min while a runner runs, its first time kept; let go once none runs', () => {
  take(a)
  const first = git(origin, 'rev-parse', REF).stdout
  a.clock = NOW + 240
  keepLock(a, true)
  assert.equal(git(origin, 'rev-parse', REF).stdout, first)   // 4 min: not yet
  a.clock = NOW + 300
  keepLock(a, true)
  assert.notEqual(git(origin, 'rev-parse', REF).stdout, first)
  assert.equal(onOrigin(), `mac-a ${utc(NOW)}`)
  assert.equal(a.state().renewed, NOW + 300)
  keepLock(a, false)
  assert.equal(onOrigin(), '')
  keepLock(b, true)                                   // holds none: nothing taken
  assert.equal(onOrigin(), '')
})

test('a lost renewal keeps the lock and stops new builds until one reaches origin', () => {
  take(a)
  renameSync(origin, origin + '.away')
  a.clock = NOW + 300
  keepLock(a, true)
  assert.deepEqual(a.state(), { host: 'mac-a', since: utc(NOW), mine: true, renewed: NOW, offline: true })
  assert.equal(take(a), 'no network: the lock on origin is not renewed, so no new build starts')
  assert.equal(take(b), 'no network: the lock on origin cannot be taken, so no build starts')
  renameSync(origin + '.away', origin)
  keepLock(a, true)                                   // at once, not 5 min later
  assert.equal(a.state().offline, false)
  assert.equal(take(a), '')
  assert.ok(existsSync(join(home, 'mac-a-state', 'origin-lock.json')))
})

test('this Mac is named by its fixed LocalHostName, not by what the network made of hostname', () => {
  const net = () => 'MacBookPro.localdomain'
  assert.equal(thisHost(() => 'Alexs-MacBook-Pro\n', net), 'Alexs-MacBook-Pro')
  assert.equal(thisHost(() => '', () => 'Alexs-MacBook-Pro.local'), 'Alexs-MacBook-Pro')
  assert.equal(thisHost(() => { throw new Error('no scutil') }, () => 'Box'), 'Box')
})
