// The shipping from run-queue.sh (ship, park, push), run for real (runner/ts/ship.ts and the parts it calls, the real
// world in shipworld.mjs) on real git in a temp HOME (homekit.mjs): a built item that parses is pushed, released and
// marked shipped under the ship lock; one that does not gets one fix session in ../pr-watch-work/fix; still failing,
// it is parked with its base's queue changes; a main that moved is replayed over, a clash settled by one rebase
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
  const sha = h.commit({ 'tool.py': 'print(1)\n', 'run.sh': 'echo hi\n' })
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

test('still failing after the fix session: parked with its base\'s queue changes, nothing released', async (it) => {
  const h = shipHome(it)
  const queued = h.commit({ 'WORK.md': WORK.replace('\n## Waiting', '3. **Third item.** *(S · feature)* New.\n\n## Waiting') },
    'WORK.md: queued Third item.')
  const sha = h.commit({ 'bad.py': 'def (\n' }, 'First item. Built.', queued)
  h.plan('noop')
  assert.equal((await h.runQueue(['ship', sha])).code, 2)
  const [queue, waiting] = h.git(h.repo, 'show', 'origin/main:WORK.md').split('## Waiting for the maintainer')
  assert.ok(!queue.includes('First item.'))
  assert.ok(queue.includes('**Third item.**'))     // the base's queue change went with it
  assert.ok(waiting.includes('it still does not parse after a fix session (bad.py; log '), waiting)
  assert.equal(h.git(h.repo, 'rev-parse', 'refs/parked/first-item'), sha)
  assert.equal(h.shipped(), h.main())
  assert.ok(existsSync(join(h.t, 'parked', 'first-item.item')))
  assert.match(h.log(), new RegExp(SAID + '  parked "First item\\.": it still does not parse'))
  assert.deepEqual(h.released(), [])
})

test('a main that moved is replayed over', async (it) => {
  const h = shipHome(it)
  h.mainMoves({ 'other.txt': 'theirs\n' })
  const sha = h.commit({ 'tool.py': 'print(1)\n' })
  await h.ok(h.runQueue(['ship', sha]))
  const head = h.main()
  assert.deepEqual(h.git(h.repo, 'log', '--format=%s', '-2', head).split('\n'), ['First item. Built.', 'Another item. On main.'])
  assert.match(h.log(), new RegExp(SAID + `  ${sha.slice(0, 7)} replayed over main: ${head.slice(0, 7)}\n`))
  assert.equal(h.shipped(), head)
})

test('a clash is settled by one session, even when Stop now came after the push took the ship lock', async (it) => {
  const h = shipHome(it)
  h.mainMoves({ 'app.py': 'x = 2\n' })
  const sha = h.commit({ 'app.py': 'x = 3\n' })
  const stopped = h.state('STOPPED')               // Stop now pressed at the first checkout: after the push took the lock
  write(join(h.repo, '.git', 'hooks', 'post-checkout'),
    `#!/bin/bash\n[ -f "${stopped}" ] || echo "2026-10-07T18:02:00 now" > "${stopped}"\n`, 0o755)
  h.plan('settle')
  await h.ok(h.runQueue(['ship', sha]))
  assert.ok(existsSync(stopped))
  assert.equal(h.git(h.repo, 'show', 'origin/main:app.py'), 'x = 2\nx = 3')
  const [call] = h.calls()
  assert.ok(afterCharter(call.argv[1]).startsWith(`A rebase stopped with conflicts in ../pr-watch-work/fix: the queue item ${sha}`))
  assert.match(h.log(), new RegExp(SAID + `  ${sha.slice(0, 7)} clashes with main \\(app\\.py\\): a short session settles it\n`))
  assert.match(h.log(), /  rebase session: the READY sha [0-9a-f]{39} is not a commit, its folder's HEAD [0-9a-f]{40} starts the same: used\n/)
})

test('park by hand with no build; push by hand', async (it) => {
  const h = shipHome(it)
  await h.ok(h.runQueue(['park', '-', 'the look is not settled', 'Second item']))
  const waiting = h.git(h.repo, 'show', 'origin/main:WORK.md').split('## Waiting for the maintainer')[1]
  assert.ok(waiting.includes('**Second item.** Parked by the queue runner'), waiting)
  assert.ok(waiting.includes('the look is not settled; nothing was built'), waiting)
  const sha = h.commit({ 'tool.py': 'print(1)\n' }, 'First item. Built.', h.main())
  await h.ok(h.runQueue(['push', sha]))
  assert.equal(h.main(), sha)
  assert.deepEqual(h.released(), ['v1.3.0'])
})
