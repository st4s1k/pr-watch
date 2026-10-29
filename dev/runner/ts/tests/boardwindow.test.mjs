// run-queue.sh board-window (tools/board-window.mjs): the window starts once. A pid file naming a live process: "open
// already", nothing starts. Else cargo builds, then the program starts, in one detached shell. Stand-ins record the
// start; no window opens and no cargo runs.
import assert from 'node:assert/strict'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { open } from '../tools/board-window.mjs'
import { tempDir } from './tempdir.mjs'

// A start that only records, and gives a child that can be let go of
const recorder = () => {
  const starts = []
  return { starts, start: (program, argv, how) => (starts.push({ program, argv, how }), { unref() {} }) }
}

const world = (it, { pid, program } = {}) => {
  const tools = tempDir(it, 'boardwindow')
  mkdirSync(join(tools, 'state'))
  if (pid) writeFileSync(join(tools, 'state', 'board-window.pid'), String(pid))
  if (program) {
    mkdirSync(join(tools, 'board-window', 'target', 'release'), { recursive: true })
    writeFileSync(join(tools, 'board-window', 'target', 'release', 'board-window'), '')
  }
  return tools
}

test('a pid file naming a live process: open already, nothing starts', (it) => {
  const { starts, start } = recorder()
  assert.equal(open(world(it, { pid: process.pid, program: true }), start, '/home'), 'open already')
  assert.deepEqual(starts, [])
})

test('a pid file naming a gone process is no window: cargo builds, then the program starts, in one detached shell', (it) => {
  const { starts, start } = recorder()
  const tools = world(it, { pid: 2 ** 22 + 12345, program: true })
  assert.equal(open(tools, start, '/home/me'), 'opening')
  assert.equal(starts.length, 1)
  assert.equal(starts[0].program, '/bin/sh')
  const [, script, , cargo, manifest, program, root] = starts[0].argv
  assert.match(script, /build --release .*; exec /)
  assert.deepEqual([cargo, manifest, root], ['/home/me/.cargo/bin/cargo', join(tools, 'board-window', 'Cargo.toml'), tools])
  assert.ok(program.endsWith('target/release/board-window'))
  assert.equal(starts[0].how.detached, true)
})

test('the pid is written at the start, so a second /devboard during a build opens nothing more', (it) => {
  const tools = world(it)
  const starts = []
  const start = (program, argv, how) => (starts.push(program), { pid: process.pid, unref() {} })
  assert.equal(open(tools, start, '/home'), 'opening')
  assert.equal(readFileSync(join(tools, 'state', 'board-window.pid'), 'utf8'), String(process.pid))
  assert.equal(open(tools, start, '/home'), 'open already')
  assert.equal(starts.length, 1)
})
