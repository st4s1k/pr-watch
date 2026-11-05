// run-queue.sh usage hands every form to the Rust program (prw-dev run usage), so the runners' gate ask changes nothing: a program
// with the gate in it gets the words and its exit status is this one's; an older one is never run (it would hand the word back).
//   node --test runner/ts/tests/usagehand.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { main } from '../tools/usage.mjs'
import { tempDir } from './tempdir.mjs'

function world(it, words) {
  const tools = tempDir(it, 'usagehand')
  mkdirSync(join(tools, 'board-window', 'target', 'release'), { recursive: true })
  if (words !== null) writeFileSync(join(tools, 'board-window', 'target', 'release', 'prw-dev'), words)
  return tools
}

test('the words go to prw-dev run usage with the tools folder, and its status comes back', (it) => {
  const tools = world(it, '... --gate [POINTS] [--cost C] [--running R]')
  const ran = []
  const code = main(['--gate', '--cost', '1'], tools, (path, args, opts) => (ran.push([path, args, opts.env.PR_WATCH_TOOLS]), { status: 2 }))
  assert.equal(code, 2)                                // a build waits
  assert.deepEqual(ran, [[join(tools, 'board-window', 'target', 'release', 'prw-dev'), ['run', 'usage', '--gate', '--cost', '1'], tools]])
})

test('a program older than the gate in Rust is not run', (it) => {
  const tools = world(it, 'an older program')
  let ran = false
  assert.equal(main(['--gate'], tools, () => (ran = true)), 1)
  assert.equal(ran, false)
})

test('no program is 1', (it) => {
  assert.equal(main(['--gate'], world(it, null), () => assert.fail('ran')), 1)
})
