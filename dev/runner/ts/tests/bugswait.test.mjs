// The feature runner's look at the Bugs queue (runner/ts/bugswait.mjs) in made-up clones with a bare origin
// (queuekit.mjs): the count comes from origin's `queue` branch fetched at the look, not from this clone's folder; the
// board's mark file holds the count and is gone at none; only the feature runner has the world at all. Run:
//   node --test runner/ts/tests/bugswait.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { envOf, item, queueClone } from './queuekit.mjs'

const BUGS = new URL('../bugswait.mjs', import.meta.url).href

// <code> in a node with bugswait.mjs as b, in the clone whose dev/ is <dev>, its lane <lane> ('' the feature runner)
const run = (dev, code, lane = '') => {
  const ran = spawnSync(process.execPath, ['--no-warnings', '--input-type=module', '-e',
    `import * as b from '${BUGS}'\nconst f = { lane: ${JSON.stringify(lane)}, s: ${JSON.stringify(join(dev, 'state'))} }\n${code}`],
    { encoding: 'utf8', env: envOf(dev) })
  if (ran.status) throw new Error(ran.stderr)
  return ran.stdout.trim()
}

test('the count is what origin has in bugs/, read fresh: a bug another Mac added counts at once', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  const other = k.secondClone()
  k.run('queuedir', ['ensure'], other)
  assert.equal(run(k.tools, 'console.log(b.bugsQueued())'), '0')
  k.node(`q.add('bugs', 'bug-a', ${JSON.stringify(item('Bug A.'))}); q.add('bugs', 'bug-b', ${JSON.stringify(item('Bug B.'))}); q.save('two bugs')`, other)
  assert.equal(run(k.tools, 'console.log(b.bugsQueued())'), '2')
  assert.equal(k.run('queuedir', ['remove', 'bugs', 'bug-a', 'shipped'], other).status, 0)
  assert.equal(run(k.tools, 'console.log(b.bugsQueued())'), '1')
})

test('a bug that is parked, or an item of another lane, does not count', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  k.node(`q.add('bugs', 'bug-a', ${JSON.stringify(item('Bug A.'))}); q.add('app', 'feat', ${JSON.stringify(item('Feat.', 'M', 'feature'))}); q.save('x')`)
  assert.equal(k.run('queuedir', ['park', 'bugs', 'bug-a', 'waits']).status, 0)
  assert.equal(run(k.tools, 'console.log(b.bugsQueued())'), '0')
})

test('the mark file holds the count and goes at none; a look that fails says what the last one said', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  k.node(`q.add('bugs', 'bug-a', ${JSON.stringify(item('Bug A.'))}); q.save('one')`)
  const mark = join(k.tools, 'state', '.queue-bugs-wait')
  run(k.tools, 'const w = b.bugsWorld(f); w.markBugs(w.bugsQueued())')
  assert.equal(readFileSync(mark, 'utf8'), '1\n')
  run(k.tools, 'b.bugsWorld(f).markBugs(0)')
  assert.ok(!existsSync(mark))
  const gone = run(k.tools, `const w = b.bugsWorld(f); const a = w.bugsQueued()
    await import('node:child_process').then((c) => c.spawnSync('git', ['-C', ${JSON.stringify(k.clone)}, 'remote', 'set-url', 'origin', '/nowhere']))
    console.log(a, w.bugsQueued())`)
  assert.equal(gone, '1 1')
})

test('the bug, tests and tools runners have no world for it', (t) => {
  const k = queueClone(t)
  for (const lane of ['bugs', 'testfix', 'tools']) assert.equal(run(k.tools, 'console.log(Object.keys(b.bugsWorld(f)).length)', lane), '0')
})
