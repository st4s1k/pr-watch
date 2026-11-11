// The runner by node, from bash (run-queue.sh, runner/tools-runner.sh and runner/ts.sh), run for real in a temp HOME
// (homekit.mjs): node found (the first that runs .ts files: on PATH, else nvm's newest by number); no node said in
// queue.log, with the lane's tag, and nothing run; a command that does not load said in one line, a loop's as its stop
// (the watchdog's doctor looks); a wrong call says how. It was devboard/tests/test_runnerts.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { existsSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { home, write } from './homekit.mjs'

// PATH with the fakes and the system's own folders: no node on it (null when the system has one there)
const barePath = (h) => [join(h.home, 'bin'), '/usr/bin', '/bin'].join(':')
const systemNode = ['/usr/bin/node', '/bin/node', '/opt/homebrew/bin/node', '/usr/local/bin/node'].some((p) => existsSync(p))

// runner/ts.sh's find_node, with <env>
const findNode = async (h, env) => (await h.run('/bin/bash', ['-c', '. runner/ts.sh; find_node'], { env })).out.trim()

// A node that says whether it runs .ts files (process.features.typescript), and does nothing else
const fakeNode = (path, typescript) => write(path, `#!/bin/sh\n[ "$1" = -p ] && echo ${typescript}\n`, 0o755)

test('a node too old for .ts files is passed over for nvm\'s newest by number; one on PATH comes first',
  { skip: systemNode && 'a node in the system\'s folders comes before nvm\'s' }, async (it) => {
    const h = home(it)
    const old = join(h.home, 'old')
    fakeNode(join(old, 'node'), 'undefined')        // node 20 on PATH: no .ts files
    for (const [v, ts] of [['v9.11.2', 'undefined'], ['v24.1.0', 'strip'], ['v22.20.0', 'strip']]) {
      fakeNode(join(h.home, '.nvm', 'versions', 'node', v, 'bin', 'node'), ts)
    }
    assert.equal(await findNode(h, { PATH: `${old}:${barePath(h)}` }),
      join(h.home, '.nvm', 'versions', 'node', 'v24.1.0', 'bin', 'node'))
    assert.equal(await findNode(h, {}), process.execPath)
  })

test('no node: said in queue.log with the lane\'s tag, nothing runs', { skip: systemNode && 'a node in the system\'s folders' },
  async (it) => {
    const h = home(it)
    const r = await h.runQueue(['pause'], { env: { PATH: barePath(h) } })
    assert.equal(r.code, 1)
    assert.match(h.log(), /^\d{4}-\d\d-\d\d \d\d:\d\d no node that runs TypeScript \(22\.18 or newer\): pause did not run\n$/)
    assert.ok(!h.there('PAUSED'))
    const tools = await h.run('/bin/bash', ['runner/tools-runner.sh', 'loop'], { env: { PATH: barePath(h) } })
    assert.equal(tools.code, 1)
    assert.ok(h.log().endsWith('[tools] no node that runs TypeScript (22.18 or newer): tools-loop did not run\n'), h.log())
    assert.ok(!existsSync(h.env.CALLS))
  })

test('no arguments prints the help and exits 2', async (it) => {
  const none = await home(it).runQueue([])
  assert.equal(none.code, 2)
  assert.match(none.out, /^run-queue\.sh watch$/m)
  assert.match(none.out, /^ {6}\S/m)                 // each command's help, indented under it
})

test('a command that does not load is said in one line, a loop\'s as its stop; a wrong call says how', async (it) => {
  const h = home(it)
  const wrong = await h.runQueue(['ship'])            // its sha missing
  assert.equal(wrong.code, 2, wrong.out + wrong.err + h.log())
  assert.match(wrong.err, /run-queue\.sh ship <sha> \[answer file\]/)
  assert.equal((await h.runQueue(['nonsense'])).code, 2)
  write(join(h.t, 'runner', 'ts', 'commands.mjs'), "throw new Error('broken')\n")
  assert.equal((await h.runQueue(['queue-bugs', 'v1.2.3', 'x.log'])).code, 1)
  assert.ok(h.log().includes('  queue-bugs failed in node: Error: broken\n'), h.log())
  assert.equal((await h.runQueue(['loop'], { env: { LANE: 'bugs' } })).code, 1)   // the watchdog's doctor looks
  assert.ok(h.log().endsWith('[bugs] stopping: the loop failed in node (Error: broken)\n'), h.log())
})
