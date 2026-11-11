// The Linux test command (runner/ts/linuxtest.ts) on a stand-in docker: a normal end, a failure, a timeout and a stop each
// leave no container, and the container is the one named prw-linux-test-<lane>, started with --rm.
// Run alone: node --no-warnings --test runner/ts/tests/linuxtest.test.mjs
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { chmodSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { containerName, linuxTest } from '../linuxtest.ts'
import { tempDir } from './tempdir.mjs'

function world({ status = 0, timedOut = false, up = true, image = true, log = 'a\nb' } = {}) {
  const w = {
    lines: [], live: new Set(), built: 0,
    dockerUp: () => up,
    hasImage: () => image,
    buildImage: () => { w.built++ },
    remove: (n) => { w.live.delete(n) },
    run: async (n) => { w.live.add(n); w.name = n; return { status, timedOut, log } },
    say: (l) => w.lines.push(l),
  }
  return w
}

test('a normal end: green, the log tail printed, no container left', async () => {
  const w = world()
  assert.equal(await linuxTest(w, 'refactor'), 'Linux: green')
  assert.deepEqual(w.lines, ['a', 'b', 'Linux: green'])
  assert.equal(w.name, 'prw-linux-test-refactor')
  assert.equal(w.live.size, 0)
})

test('a failure and a timeout say so and leave no container', async () => {
  const bad = world({ status: 101 })
  assert.equal(await linuxTest(bad, 'refactor'), 'Linux: fails')
  assert.equal(bad.live.size, 0)
  const slow = world({ timedOut: true, status: 137 })
  assert.equal(await linuxTest(slow, 'refactor'), 'Linux: timed out')
  assert.equal(slow.live.size, 0)
})

test('the image is built once, only when missing; Docker down is skipped', async () => {
  const w = world({ image: false })
  await linuxTest(w, 'refactor')
  assert.equal(w.built, 1)
  assert.equal(await linuxTest(world({ up: false }), 'refactor'), 'Linux: skipped, Docker not running')
})

test('a lane name with odd characters still makes a valid container name', () => {
  assert.equal(containerName('Ru st/1'), 'prw-linux-test-Ru-st-1')
  assert.equal(containerName(''), 'prw-linux-test-dev')
})

// The real command with a stand-in docker on PATH: it records containers in a folder, each with the pid of its `run`;
// `rm` ends that `run`, as docker rm -f ends the container and with it the docker run client. HOME is the test's own, so the
// command takes its own cargo lock (~/.cargo/prw-test.lock), never the one a runner's cargo test holds on this Mac
const CLI = new URL('../cli.mjs', import.meta.url).pathname
function standIn(t, runBody) {
  const root = tempDir(t, 'lt')
  const bin = join(root, 'bin'), live = join(root, 'live')
  mkdirSync(bin); mkdirSync(live); mkdirSync(join(root, 'work', 'rust'), { recursive: true })
  writeFileSync(join(bin, 'docker'), `#!/bin/bash
case "$1" in
  info|image) exit 0 ;;
  rm) kill "$(cat "${live}/$3" 2>/dev/null)" 2>/dev/null; rm -f "${live}/$3"; exit 0 ;;
  run) shift; [ "$1" = --rm ] || { echo no --rm >&2; exit 9; }; echo $$ > "${live}/$3"
       ${runBody} ;;
esac
`)
  chmodSync(join(bin, 'docker'), 0o755)
  return { root, live, bin, work: join(root, 'work') }
}
const runCli = (s, env = {}) => spawn('node', ['--no-warnings', CLI, 'linux-test', s.work],
  { env: { ...process.env, PATH: `${s.bin}:${process.env.PATH}`, PRW_DOCKER: join(s.bin, 'docker'), HOME: s.root, LANE: 'refactor', ...env }, stdio: ['ignore', 'pipe', 'pipe'] })
const ended = (child) => new Promise((done) => { let out = ''; child.stdout.on('data', (c) => { out += c }); child.on('close', (code) => done({ code, out })) })

test('the command ends green and the container is gone', async (t) => {
  const s = standIn(t, 'echo test ok; exit 0')
  const { code, out } = await ended(runCli(s))
  assert.equal(code, 0)
  assert.match(out, /Linux: green/)
  assert.deepEqual(readdirSync(s.live), [])
})

test('the command fails and the container is gone', async (t) => {
  const s = standIn(t, 'echo boom; exit 101')
  const { code, out } = await ended(runCli(s))
  assert.equal(code, 1)
  assert.match(out, /Linux: fails/)
  assert.deepEqual(readdirSync(s.live), [])
})

test('the command stopped by a signal removes the container before it exits', async (t) => {
  const s = standIn(t, 'exec sleep 30')   // exec: the recorded pid is the sleep itself
  const child = runCli(s)
  t.after(() => child.kill('SIGKILL'))   // a failed wait leaves no command running
  const done = ended(child)
  for (let i = 0; i < 100 && !existsSync(join(s.live, 'prw-linux-test-refactor')); i++) await new Promise((r) => setTimeout(r, 50))
  assert.ok(existsSync(join(s.live, 'prw-linux-test-refactor')), 'the container was started and named')
  child.kill('SIGTERM')
  await done
  assert.deepEqual(readdirSync(s.live), [])
})
