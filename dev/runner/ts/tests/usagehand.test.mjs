// cli.mjs hands a Rust tool's words to the program (runner/ts/rusttool.mjs: prw-dev run <name>), so the runners' gate ask and the
// hooks change nothing: the program gets the words and its exit status is this one's; a program that lacks the command (75) is
// built once and asked again, except for `usage`, which never builds. groom and docsweep go over only for the verbs Rust runs.
//   node --test runner/ts/tests/usagehand.test.mjs
import assert from 'node:assert/strict'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { hand, handed } from '../rusttool.mjs'
import { tempDir } from './tempdir.mjs'

function world(it, built = true) {
  const tools = tempDir(it, 'usagehand')
  mkdirSync(join(tools, 'board-window', 'target', 'release'), { recursive: true })
  if (built) writeFileSync(join(tools, 'board-window', 'target', 'release', 'prw-dev'), 'a program')
  return tools
}

// A stand-in for spawnSync: the program answers <answers> in turn (cargo always 0); what it was run with is in <ran>
function standIn(ran, answers) {
  return (path, args, opts) => {
    ran.push([path.split('/').at(-1), args, opts.env?.PR_WATCH_TOOLS])
    return { status: path.endsWith('cargo') ? 0 : answers.shift() }
  }
}

test('the words go to prw-dev run <name> with the tools folder, and its status comes back', (it) => {
  const tools = world(it)
  const ran = []
  assert.equal(hand('usage', ['--gate', '--cost', '1'], tools, standIn(ran, [2])), 2)   // a build waits
  assert.deepEqual(ran, [['prw-dev', ['run', 'usage', '--gate', '--cost', '1'], tools]])
})

test('no program is 1', (it) => {
  assert.equal(hand('usage', ['--gate'], world(it, false), () => assert.fail('ran')), 1)
})

test('a program that lacks the command (75) is built once and asked again; usage is never built', (it) => {
  const tools = world(it)
  const ran = []
  assert.equal(hand('tools-flight', ['clear'], tools, standIn(ran, [75, 0]), tools), 0)
  assert.deepEqual(ran.map(([program]) => program), ['prw-dev', 'cargo', 'prw-dev'])
  assert.ok(readFileSync(join(tools, 'state', 'prw-dev.log'), 'utf8') === '')   // cargo's words go there (the stand-in said none)
  const again = []
  assert.equal(hand('health-check', [], tools, standIn(again, [75, 75]), tools), 1)   // still none after the build
  assert.deepEqual(again.map(([program]) => program), ['prw-dev', 'cargo', 'prw-dev'])
  const never = []
  assert.equal(hand('usage', ['--gate'], tools, standIn(never, [75]), tools), 1)
  assert.deepEqual(never.map(([program]) => program), ['prw-dev'])   // no build: the gate's ask holds a lock
})

test('groom and docsweep are handed over for their list and record verbs, not for the ones that start a session', () => {
  for (const [name, verb] of [['groom', 'turn'], ['groom', 'begin'], ['groom', 'drop'], ['groom', 'move'], ['groom', 'words'], ['groom', 'summary'],
    ['docsweep', 'begin'], ['docsweep', 'drift'], ['docsweep', 'picture'], ['docsweep', 'queue']]) assert.ok(handed(name, [verb, 'x']), `${name} ${verb}`)
  for (const [name, ...args] of [['groom', 'sweep'], ['groom', 'queues'], ['groom', 'tools'], ['groom', '--help'], ['groom'], ['docsweep', 'run', '--now'],
    ['docsweep', 'start']]) assert.ok(!handed(name, args), `${name} ${args.join(' ')}`)
  assert.ok(handed('queuedir', ['sync']) && handed('usage'))   // a whole command, whatever its words
})

test('the runners\' switches, the starts and the stops are handed over', () => {
  assert.ok(handed('pause') && handed('start-bugs') && handed('unwatch') && handed('pause-at', ['bugs', 'a title']))
  assert.ok(handed('start') && handed('boot') && handed('restart') && handed('restart-wait'))
  assert.ok(handed('stop') && handed('stop-all') && handed('stop-wait') && handed('health'))
  assert.ok(handed('vip') && handed('unvip') && handed('part-built'))
  assert.ok(handed('park', ['-', 'a why', 'A title', 'bugs']) && handed('release') && handed('push', ['abc']) && handed('ship-docs', ['x']))   // the shipping by hand
})
