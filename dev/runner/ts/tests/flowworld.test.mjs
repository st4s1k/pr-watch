// The flow watch's real world (runner/ts/flowworld.mjs) on a temp folder: the sessions' records in a made-up
// ~/.claude/sessions, a made-up claude first on PATH (what it was given, what it printed), a made-up prw.
// Never the live sessions or the app. Run by node's own test runner:
//   node --no-warnings --test runner/ts/tests/flowworld.test.mjs
import assert from 'node:assert/strict'
import { chmodSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { flowWorld, tellSession } from '../flowworld.mjs'
import { tempDir } from './tempdir.mjs'

const script = (path, body) => {
  writeFileSync(path, `#!/bin/bash\n${body}\n`)
  chmodSync(path, 0o755)
}
const record = (dir, file, row) => writeFileSync(join(dir, file), JSON.stringify(row))

// A sessions folder with the live dev session (this test's own pid) and a claude that prints <says>
function setup(it, says) {
  const home = tempDir(it, 'flowworld')
  const dir = join(home, 'sessions')
  const bin = join(home, 'bin')
  mkdirSync(dir)
  mkdirSync(bin)
  script(join(bin, 'claude'), `printf '%s\\n' "$@" > "${home}/args"\npwd > "${home}/cwd"\n${says}`)
  const path = process.env.PATH
  process.env.PATH = `${bin}:${path}`
  it.after(() => {
    process.env.PATH = path
  })
  return { home, dir, folder: home }
}

test('a live session by that name gets the message through one claude run, in the folder given', (it) => {
  const { home, dir, folder } = setup(it, 'echo SENT')
  record(dir, '1.json', { pid: process.pid, name: 'dev-chat', messagingSocketPath: '/tmp/cc-socks/1.sock', updatedAt: 1 })
  assert.deepEqual(tellSession('dev-chat', 'Flow: a\nFlow: b', folder, dir), { status: 'sent', why: '' })
  const args = readFileSync(join(home, 'args'), 'utf8')
  assert.match(args, /uds:\/tmp\/cc-socks\/1\.sock/)
  assert.match(args, /Flow: a\nFlow: b/)
  assert.match(args, /--model\nhaiku\n--tools\nSendMessage,ToolSearch\n/)
  assert.equal(readFileSync(join(home, 'cwd'), 'utf8').trim(), realpathSync(folder))
})

test('the newest live session by that name; a gone one, another name, or none is not reached', (it) => {
  const { home, dir, folder } = setup(it, 'echo SENT')
  assert.equal(tellSession('dev-chat', 'x', folder, dir).status, 'unreached')
  record(dir, '1.json', { pid: 999999999, name: 'dev-chat', messagingSocketPath: '/tmp/gone.sock', updatedAt: 9 })
  record(dir, '2.json', { pid: process.pid, name: 'other', messagingSocketPath: '/tmp/other.sock', updatedAt: 9 })
  record(dir, '3.json', { pid: process.pid, name: 'dev-chat', messagingSocketPath: '/tmp/old.sock', updatedAt: 1 })
  record(dir, '4.json', { pid: process.pid, name: 'dev-chat', messagingSocketPath: '/tmp/new.sock', updatedAt: 2 })
  writeFileSync(join(dir, '5.json'), 'not json')
  assert.equal(tellSession('dev-chat', 'x', folder, dir).status, 'sent')
  assert.match(readFileSync(join(home, 'args'), 'utf8'), /uds:\/tmp\/new\.sock/)
  assert.deepEqual(tellSession('dev-chat', 'x', folder, join(home, 'none')),
    { status: 'unreached', why: 'no live session named dev-chat' })
})

test('HELD counts as sent; FAILED and an empty run are failed, with why', (it) => {
  const { home, dir, folder } = setup(it, 'echo "HELD waits for an approval"')
  record(dir, '1.json', { pid: process.pid, name: 'dev-chat', messagingSocketPath: '/tmp/1.sock', updatedAt: 1 })
  assert.equal(tellSession('dev-chat', 'x', folder, dir).status, 'sent')
  script(join(home, 'bin', 'claude'), 'echo "**FAILED** no such socket"')
  assert.deepEqual(tellSession('dev-chat', 'x', folder, dir), { status: 'failed', why: 'no such socket' })
  script(join(home, 'bin', 'claude'), 'echo "error: not logged in" >&2; exit 1')
  assert.deepEqual(tellSession('dev-chat', 'x', folder, dir), { status: 'failed', why: 'error: not logged in' })
})

test('the prw reads: the words they pass, their JSON; a failing prw is a reason', (it) => {
  const { home } = setup(it, '')
  script(join(home, 'prw'), `echo "$@" >> "${home}/prw.args"\necho '{"version":1,"tables":[]}'`)
  const world = flowWorld({ s: home }, join(home, 'prw'))
  assert.deepEqual(world.tables(), { json: { version: 1, tables: [] } })
  assert.deepEqual(world.moves('2026-11-02'), { json: { version: 1, tables: [] } })
  assert.equal(readFileSync(join(home, 'prw.args'), 'utf8'), 'tables --json\nstate moves --since 2026-11-02 --json\n')
  script(join(home, 'bad'), 'echo oops >&2; exit 2')
  assert.deepEqual(flowWorld({ s: home }, join(home, 'bad')).tables(), { failed: 'prw tables --json failed (exit 2): oops' })
  assert.deepEqual(flowWorld({ s: home }, join(home, 'missing')).tables(), { failed: 'prw is not found' })
})

test('the dev chat is found by the clone folder, whatever its name', (it) => {
  const { dir, folder } = setup(it, 'echo SENT')
  const repo = join(folder, 'clone')
  mkdirSync(repo)
  const was = process.env.PR_WATCH_REPO
  process.env.PR_WATCH_REPO = repo
  it.after(() => {
    if (was === undefined) delete process.env.PR_WATCH_REPO
    else process.env.PR_WATCH_REPO = was
  })
  record(dir, '1.json', { pid: process.pid, name: 'topic-x', cwd: folder, messagingSocketPath: '/tmp/other.sock', updatedAt: 9 })
  assert.equal(tellSession('pr-watch-dev', 'x', folder, dir).status, 'unreached')
  record(dir, '2.json', { pid: process.pid, name: 'topic-x', cwd: repo, messagingSocketPath: '/tmp/mine.sock', updatedAt: 1 })
  assert.equal(tellSession('pr-watch-dev', 'x', folder, dir).status, 'sent')
  assert.match(readFileSync(join(folder, 'args'), 'utf8'), /uds:\/tmp\/mine\.sock/)
})

test('manualChecks: the app\'s config.json says check_interval 0; none or other is not Manual', (it) => {
  const { home } = setup(it, '')
  const app = join(home, 'Library', 'Application Support', 'PR Watch')
  mkdirSync(app, { recursive: true })
  const manual = () => flowWorld({ s: home }, join(home, 'prw'), home).manualChecks()
  assert.equal(manual(), false)
  writeFileSync(join(app, 'config.json'), '{"check_interval": 0}')
  assert.equal(manual(), true)
  writeFileSync(join(app, 'config.json'), '{"check_interval": 60}')
  assert.equal(manual(), false)
  writeFileSync(join(app, 'config.json'), '{}')
  assert.equal(manual(), false)
})
