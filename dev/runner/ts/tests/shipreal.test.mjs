// The shipping from run-queue.sh (ship, park, push), run for real (runner/ts/ship.ts and the parts it calls, the real
// world in shipworld.mjs) on real git in a temp HOME (homekit.mjs): a built item that parses is pushed, released and
// marked shipped under the ship lock; one that does not gets one fix session in ../pr-watch-work/fix; still failing,
// its item is parked in dev/queue/parked/; a ship moves its item to dev/queue/done/ and writes no WORK.md; a main that moved is replayed over, a clash settled by one rebase
// session, which starts even when Stop now came after the push took the ship lock; park by hand with no build, and push
// by hand. The parts themselves, on made-up worlds: ship.test.mjs, park.test.mjs, push.test.mjs. A bare origin, a clone
// at ~/Workspace/pr-watch, a fake bin/release.sh, a fake claude; never a real GitHub. It was
// devboard/tests/test_shipping.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { afterCharter, read, SAID, write } from './homekit.mjs'
import { shipHome as made, WORK } from './shiphome.mjs'

// The fake claude, in ../pr-watch-work/fix: "fixparse" (bad.py fixed and amended), "noop" (the commit as it is),
// "settle" (each conflict keeps both sides, the rebase goes on)
const CLAUDE = `
const fix = join(env.HOME, 'Workspace', 'pr-watch-work', 'fix')
if (step === 'fixparse') {
  writeFileSync(join(fix, 'bad.py'), 'x = 1\\n')
  git(fix, 'commit', '-q', '-a', '--amend', '--no-edit')
  result = 'READY ' + git(fix, 'rev-parse', 'HEAD') + ' fix'
} else if (step === 'noop') {
  result = 'READY ' + git(fix, 'rev-parse', 'HEAD') + ' fix'
} else if (step === 'settle') {
  for (const path of git(fix, 'diff', '--name-only', '--diff-filter=U').split('\\n').filter(Boolean)) {
    const full = join(fix, path)
    writeFileSync(full, readFileSync(full, 'utf8').split('\\n').filter((l) => !/^(<<<<<<<|=======|>>>>>>>)/.test(l)).join('\\n'))
    git(fix, 'add', path)
  }
  spawnSync('git', ['-C', fix, 'rebase', '--continue'], { env: { ...env, GIT_EDITOR: 'true' } })
  const head = git(fix, 'rev-parse', 'HEAD')
  result = 'READY ' + head.slice(0, 19) + head.slice(20) + ' rebase'
}
`

// A ship home (shiphome.mjs) with the fake claude above
const shipHome = (it) => {
  const h = made(it)
  h.claude(CLAUDE)
  return h
}

test('a build that parses is pushed, released and marked shipped, under the ship lock; no session', async (it) => {
  const h = shipHome(it)
  const sha = h.commit({ 'docs/tool.txt': 'print(1)\n', 'run.sh': 'echo hi\n' })
  await h.ok(h.runQueue(['ship', sha]))
  assert.equal(h.main(), sha)
  assert.equal(h.shipped(), sha)
  assert.deepEqual(h.released(), ['v1.3.0'])
  const log = h.log()
  assert.match(log, new RegExp(SAID + `  ${sha.slice(0, 7)} parses \\(the tests job tests its release\\)\n`))
  assert.match(log, new RegExp(SAID + `  pushed ${sha.slice(0, 7)} to main\n`))
  assert.match(log, new RegExp(SAID + '  released v1\\.3\\.0\n'))
  assert.deepEqual(h.calls(), [])
  assert.ok(!h.there('.ship.lock'))
  assert.equal(read(h.env.RELEASED + '.for'), 'the runner: release v1.3.0\n')   // who holds the lock, what for, as it cuts
})

test('a build that does not parse gets one fix session in the fix folder, then ships', async (it) => {
  const h = shipHome(it)
  const sha = h.commit({ 'bad.py': 'def (\n' })
  h.plan('fixparse')
  await h.ok(h.runQueue(['ship', sha]))
  const fixed = h.main()
  assert.notEqual(fixed, sha)
  assert.equal(h.git(h.repo, 'show', `${fixed}:bad.py`), 'x = 1')
  assert.match(h.log(), new RegExp(SAID + `  ${sha.slice(0, 7)} does not parse: bad\\.py\n`))
  assert.match(read(join(h.t, 'sessions', `syntax-${sha.slice(0, 7)}.log`)), /SyntaxError/)
  const [call] = h.calls()
  assert.equal(call.cwd, h.repo)
  assert.ok(afterCharter(call.argv[1]).startsWith(`Scripts of commit ${sha} do not parse`))
})

test('still failing after the fix session: its item parked in dev/queue/parked/app/, WORK.md untouched, nothing released', async (it) => {
  const h = shipHome(it)
  await h.queueItems('First item.', 'Second item.')
  const sha = h.commit({ 'bad.py': 'def (\n' }, 'First item. Built.')
  h.plan('noop')
  assert.equal((await h.runQueue(['ship', sha, '', 'First item.'])).code, 2)
  const parked = read(join(h.t, 'queue', 'parked', 'app', 'first-item.json'))
  assert.ok(parked.includes('it still does not parse after a fix session (bad.py; log '), parked)
  assert.ok(!existsSync(join(h.t, 'queue', 'app', 'first-item.json')))
  assert.ok(existsSync(join(h.t, 'queue', 'app', 'second-item.json')))   // the queue goes on
  assert.equal(h.git(h.repo, 'rev-parse', 'refs/parked/first-item'), sha)
  assert.equal(h.git(h.repo, 'show', 'origin/main:WORK.md'), WORK.trim())
  assert.equal(h.shipped(), h.main())
  assert.match(h.log(), new RegExp(SAID + '  parked "First item\\.": it still does not parse'))
  assert.deepEqual(h.released(), [])
})

test('a ship moves the item to done/<lane>/ and touches neither file', async (it) => {
  const h = shipHome(it)
  await h.queueItems('First item.', 'Second item.')
  const sha = h.commit({ 'docs/tool.txt': 'print(1)\n' }, 'First item. Built.')
  await h.ok(h.runQueue(['ship', sha, '', 'First item.']))
  const q = join(h.t, 'queue')                      // its done file is in its done commit: the ship's next commit took it off the disk
  const done = h.git(q, 'show', `${h.git(q, 'log', '-1', '--format=%H', '--grep=^done: First item')}:done/app/first-item.json`)
  assert.equal(JSON.parse(done).done.sha, sha.slice(0, 7), done)
  assert.ok(!existsSync(join(q, 'done', 'app', 'first-item.json')))
  assert.ok(!existsSync(join(h.t, 'queue', 'app', 'first-item.json')))
  assert.ok(existsSync(join(h.t, 'queue', 'app', 'second-item.json')))
  assert.equal(h.git(h.repo, 'diff', '--name-only', h.base, h.main()), 'docs/tool.txt')   // WORK.md, tests-work.md: not in it
})

test('a main that moved is replayed over', async (it) => {
  const h = shipHome(it)
  h.mainMoves({ 'other.txt': 'theirs\n' })
  const sha = h.commit({ 'docs/tool.txt': 'print(1)\n' })
  await h.ok(h.runQueue(['ship', sha]))
  const head = h.main()
  assert.deepEqual(h.git(h.repo, 'log', '--format=%s', '-2', head).split('\n'), ['First item. Built.', 'Another item. On main.'])
  assert.match(h.log(), new RegExp(SAID + `  ${sha.slice(0, 7)} replayed over main: ${head.slice(0, 7)}\n`))
  assert.equal(h.shipped(), head)
})

test('a clash is settled by one session, even when Stop now came after the push took the ship lock', async (it) => {
  const h = shipHome(it)
  h.mainMoves({ 'app/app.txt': 'x = 2\n' })
  const sha = h.commit({ 'app/app.txt': 'x = 3\n' })
  const stopped = h.state('STOPPED')               // Stop now pressed at the first checkout: after the push took the lock
  write(join(h.repo, '.git', 'hooks', 'post-checkout'),
    `#!/bin/bash\n[ -f "${stopped}" ] || echo "2026-10-07T18:02:00 now" > "${stopped}"\n`, 0o755)
  h.plan('settle')
  await h.ok(h.runQueue(['ship', sha]))
  assert.ok(existsSync(stopped))
  assert.equal(h.git(h.repo, 'show', 'origin/main:app/app.txt'), 'x = 2\nx = 3')
  const [call] = h.calls()
  assert.ok(afterCharter(call.argv[1]).startsWith(`A rebase stopped with conflicts in ../pr-watch-work/fix: the queue item ${sha}`))
  assert.match(h.log(), new RegExp(SAID + `  ${sha.slice(0, 7)} clashes with main \\(app/app\\.txt\\): a short session settles it\n`))
  assert.match(h.log(), /  rebase session: the READY sha [0-9a-f]{39} is not a commit, its folder's HEAD [0-9a-f]{40} starts the same: used\n/)
})

test('park by hand with no build; push by hand', async (it) => {
  const h = shipHome(it)
  await h.queueItems('First item.', 'Second item.')
  await h.ok(h.runQueue(['park', '-', 'the look is not settled', 'Second item']))
  const parked = read(join(h.t, 'queue', 'parked', 'app', 'second-item.json'))
  assert.ok(parked.includes('the look is not settled'), parked)
  assert.equal(h.git(h.repo, 'show', 'origin/main:WORK.md'), WORK.trim())
  const sha = h.commit({ 'docs/tool.txt': 'print(1)\n' }, 'First item. Built.', h.main())
  await h.ok(h.runQueue(['push', sha]))
  assert.equal(h.main(), sha)
  assert.deepEqual(h.released(), ['v1.3.0'])
})
