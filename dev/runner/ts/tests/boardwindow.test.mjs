// run-queue.sh board-window (tools/board-window.mjs): the window starts once. A pid file naming a live process: "open
// already", nothing starts. Else cargo builds, then the program starts, in one detached shell. Stand-ins record the
// start; no window opens and no cargo runs.
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, readFileSync, symlinkSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { ALREADY, main, open, restart } from '../tools/board-window.mjs'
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

test('a pid file naming a live process: the open one is brought forward, nothing starts', (it) => {
  const { starts, start } = recorder()
  const tools = world(it, { pid: process.pid, program: true })
  assert.equal(open(tools, start, '/home'), ALREADY)
  assert.ok(existsSync(join(tools, 'state', 'board-window.front')), 'the open window was not asked to come forward')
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

test('the pid is written at the start, so a second start during a build opens nothing more', (it) => {
  const tools = world(it)
  const starts = []
  const start = (program, argv, how) => (starts.push(program), { pid: process.pid, unref() {} })
  assert.equal(open(tools, start, '/home'), 'opening')
  assert.equal(readFileSync(join(tools, 'state', 'board-window.pid'), 'utf8'), String(process.pid))
  assert.equal(open(tools, start, '/home'), ALREADY)
  assert.equal(starts.length, 1)
})

// A build that only records (before any start), and answers with a status and what cargo said
const builder = (order, status = 0, stderr = '') => (program, argv, how) => (order.push(['build', program, argv, how.cwd]), { status, stderr })

test('restart builds, then starts the program with the old window\'s place, though a live pid file is there', (it) => {
  const tools = world(it, { pid: process.pid, program: true })
  const order = []
  const start = (program, argv, how) => (order.push(['start', program, argv, how]), { pid: 4242, unref() {} })
  assert.equal(restart(tools, '10,20,1100,900', start, builder(order), '/home/me'), 'restarted')
  assert.deepEqual(order.map((o) => o[0]), ['build', 'start'])
  assert.equal(order[0][1], '/home/me/.cargo/bin/cargo')
  assert.deepEqual(order[0][2], ['build', '--release', '--manifest-path', join(tools, 'board-window', 'Cargo.toml')])
  assert.ok(order[1][1].endsWith('target/release/board-window'))
  assert.deepEqual(order[1][2], [tools, '10,20,1100,900'])
  assert.equal(order[1][3].detached, true)
  assert.equal(readFileSync(join(tools, 'state', 'board-window.pid'), 'utf8'), '4242')
})

test('a failed build starts nothing, says its last error line and main returns 1', (it) => {
  const tools = world(it, { pid: process.pid, program: true })
  const order = []
  const start = (program) => (order.push(['start', program]), { pid: 1, unref() {} })
  const build = builder(order, 101, 'warning: x\nerror: could not compile `board-window`\n\nnote: more\n')
  assert.deepEqual(restart(tools, '1,2,3,4', start, build, '/home'), { failed: 'error: could not compile `board-window`' })
  const errors = []
  const was = console.error
  console.error = (line) => errors.push(line)
  try {
    assert.equal(main(['restart', '1,2,3,4'], tools, start, build), 1)
  } finally {
    console.error = was
  }
  assert.deepEqual(order.map((o) => o[0]), ['build', 'build'])
  assert.deepEqual(errors, ['error: could not compile `board-window`'])
})

test('restart with no place still tells the new window it is a restart, so it waits for the old one', (it) => {
  const tools = world(it, { pid: process.pid, program: true })
  const order = []
  const start = (program, argv, how) => (order.push(argv), { pid: 4243, unref() {} })
  restart(tools, undefined, start, builder([]), '/home/me')
  assert.deepEqual(order[0], [tools, 'restart'])
})

test('restart starts the app\'s link when it points at this clone\'s program, else the crate\'s program', (it) => {
  const tools = world(it, { program: true })
  const home = tempDir(it, 'bwhome')
  const crate = join(tools, 'board-window')
  const own = join(crate, 'target', 'release', 'board-window')
  const macos = join(home, 'Applications', 'Devboard.app', 'Contents', 'MacOS')
  mkdirSync(macos, { recursive: true })
  symlinkSync(own, join(macos, 'board-window'))
  const started = (h) => {
    const order = []
    const start = (program) => (order.push(program), { pid: 1, unref() {} })
    restart(tools, undefined, start, builder([]), h)
    return order[0]
  }
  assert.equal(started(home), join(macos, 'board-window'))
  const other = tempDir(it, 'bwother')
  mkdirSync(join(other, 'Applications', 'Devboard.app', 'Contents', 'MacOS'), { recursive: true })
  symlinkSync('/elsewhere/board-window', join(other, 'Applications', 'Devboard.app', 'Contents', 'MacOS', 'board-window'))
  assert.equal(started(other), own, 'a link to another clone')
})
