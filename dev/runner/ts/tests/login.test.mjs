// The login wait (runner/ts/login.ts, waits.ts) on made-up worlds: the first login end writes state/login-failed, every
// Claude session start is held while it is there ("login failed at 17:32, waiting", said once), one probe at most every
// 5 min, and when it works the file goes and "...; started again at 17:58" is said once. Run by node's own test runner
// (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { loginFailed, loginWhy, PROBE_EVERY } from '../login.ts'
import { ready } from '../waits.ts'
import { loginWorld } from '../loginworld.mjs'
import { tempDir } from './tempdir.mjs'

// A made-up login world: the file's text, the clock (seconds; HH:MM from it), the probe's answers one a call
function kit({ file = '', now = 0, probes = [] } = {}) {
  const w = { file, now, probed: 0, said: [], wrote: 0 }
  w.read = () => w.file
  w.write = (text) => { w.file = text; w.wrote++ }
  w.clear = () => { w.file = '' }
  w.seconds = () => w.now
  w.clock = () => `${String(Math.floor(w.now / 3600)).padStart(2, '0')}:${String(Math.floor(w.now / 60) % 60).padStart(2, '0')}`
  w.probe = () => { w.probed++; return probes.shift() ?? false }
  w.say = (line) => w.said.push(line)
  return w
}

test('the first login end writes the file with its time, a second one leaves it', () => {
  const w = kit({ now: 17 * 3600 + 32 * 60 })
  loginFailed(w)
  loginFailed(Object.assign(w, { now: w.now + 60 }))
  assert.equal(w.file, `17:32\n${17 * 3600 + 32 * 60}\n`)
  assert.equal(w.wrote, 1)
})

test('no file: nothing holds; a file: held, one probe per 5 min, a failing probe keeps the file, a working one removes it', () => {
  const none = kit()
  assert.equal(loginWhy(none), '')
  assert.equal(none.probed, 0)
  const w = kit({ probes: [false, true] })
  loginFailed(w)
  assert.equal(loginWhy(w), 'login failed at 00:00, waiting')
  w.now += PROBE_EVERY - 1
  assert.equal(loginWhy(w), 'login failed at 00:00, waiting')
  assert.equal(w.probed, 0)                                         // not yet
  w.now += 1
  assert.equal(loginWhy(w), 'login failed at 00:00, waiting')       // the probe fails
  assert.equal(w.probed, 1)
  w.now += 60
  assert.equal(loginWhy(w), 'login failed at 00:00, waiting')
  assert.equal(w.probed, 1)                                         // 5 min since the last probe, not the first
  w.now += PROBE_EVERY
  assert.equal(loginWhy(w), '')                                     // it works
  assert.equal(w.probed, 2)
  assert.equal(w.file, '')
  assert.deepEqual(w.said, ['login failed at 00:00, waiting; started again at 00:11'])
})

test('a lane waits in ready() while the file is there, says it once, and goes on when the probe works', () => {
  const login = kit({ probes: [true] })
  loginFailed(login)
  const w = {
    said: [], slept: [], login,
    stopped: () => '', paused: () => false, came: () => false, red: () => null, macWaits: () => [],
    say: (line) => w.said.push(line),
    sleep: (s) => { w.slept.push(s); login.now += s },
  }
  assert.equal(ready(w, '', ''), true)
  assert.deepEqual(w.slept, Array(10).fill(30))                     // 5 min in 30 s looks
  assert.deepEqual(w.said, ['login failed at 00:00, waiting', 'resumed: nothing paused, the health check is green'])
  assert.deepEqual(login.said, ['login failed at 00:00, waiting; started again at 00:05'])
})

test('the real world: the file in state/, the clock and the line; a missing file reads as none', (it) => {
  const s = tempDir(it, 'login')
  const w = loginWorld({ s, log: `${s}/queue.log`, tag: '' })
  assert.equal(w.read(), '')
  w.write('17:32\n1000\n')
  assert.equal(w.read(), '17:32\n1000\n')
  w.clear()
  assert.equal(w.read(), '')
  assert.match(w.clock(), /^\d\d:\d\d$/)
})
