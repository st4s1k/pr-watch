// run-queue.sh help: each command, part and tool says what it does in its own code (commands.mjs, parts.mjs, the
// tool's USAGE), and `help` and `<name> --help` print it. Run by node's own test runner (devboard/check.sh runner):
//   node --no-warnings --test runner/ts/tests/help.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, readdirSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { COMMANDS } from '../commands.mjs'
import { PARTS } from '../parts.mjs'

const TS = join(dirname(fileURLToPath(import.meta.url)), '..')
const DEV = join(TS, '..', '..')
const toolNames = readdirSync(join(TS, 'tools')).filter((n) => n.endsWith('.mjs')).map((n) => n.slice(0, -4)).sort()

// Every usage text, with the line its block starts with in `help`
const usages = async () => {
  const all = [
    ...Object.entries(COMMANDS).map(([n, c]) => ({ n, ...c, start: `run-queue.sh ${n}` })),
    ...Object.entries(PARTS).map(([n, c]) => ({ n, ...c, start: `node runner/ts/cli.mjs ${n}` })),
  ]
  for (const n of toolNames) {
    const { USAGE } = await import(`../tools/${n}.mjs`)
    all.push({ n, ...USAGE, start: `run-queue.sh ${n}` })
  }
  return all
}

const cli = (...args) => spawnSync(process.execPath, ['--no-warnings', join(TS, 'cli.mjs'), ...args], { encoding: 'utf8' })

test('every command, part and tool has a usage text', async () => {
  for (const c of Object.values(COMMANDS)) assert.match(c.help, /\S/)
  for (const p of Object.values(PARTS)) assert.match(p.help, /\S/)
  for (const n of toolNames) {
    const { USAGE } = await import(`../tools/${n}.mjs`)
    assert.equal(typeof USAGE?.args, 'string', n)
    assert.match(USAGE.help, /\S/, n)
  }
})

test('help lists every command, part and tool', async () => {
  const ran = cli('help')
  assert.equal(ran.status, 0)
  const lines = ran.stdout.split('\n')
  for (const u of await usages()) {
    assert.ok(lines.some((l) => l === u.start || l.startsWith(u.start + ' ')), `no line for ${u.n}`)
  }
})

test('<name> --help prints that one alone', () => {
  for (const [name, other] of [['start', 'run-queue.sh stop-all'], ['api-credit', 'run-queue.sh antigravity']]) {
    const ran = cli(name, '--help')
    assert.equal(ran.status, 0, name)
    assert.ok(ran.stdout.startsWith(`run-queue.sh ${name}`), name)
    assert.ok(!ran.stdout.includes(other), name)
    assert.equal(ran.stdout.split('\n').filter((l) => l.startsWith('run-queue.sh ')).length, 1, name)
  }
})

test('<part> --help prints that one alone, as node runner/ts/cli.mjs <part>', () => {
  const ran = cli('nap', '--help')
  assert.equal(ran.status, 0)
  assert.ok(ran.stdout.startsWith('node runner/ts/cli.mjs nap <seconds> [file]'), ran.stdout)
})

test('an unknown name with --help falls to the usage', () => {
  const ran = cli('no-such-thing', '--help')
  assert.equal(ran.status, 2)
  assert.match(ran.stderr, /^usage: run-queue\.sh start/)
})

test('no usage text names a file that does not exist', async () => {
  const token = /[\w.-]*\/[\w./-]+|[\w-]+\.(ts|mjs|sh|py|json|md|log|txt)\b/g
  const folder = /^(runner|devboard|specs|usage|pictures|hooks|skills|memory|defaults|dev|docs)\//
  const bad = []
  for (const u of await usages()) {
    for (const raw of `${u.args} ${u.help}`.match(token) ?? []) {
      const t = raw.replace(/[.,:;)]+$/, '')
      if (/[<$~*|]/.test(t) || /^(state|refs|dev\/queue)\//.test(t)) continue   // runtime, or on the queue branch
      if (!folder.test(t) && !/\.[a-z]+$/.test(t)) continue
      if (![DEV, join(DEV, 'runner', 'ts'), join(DEV, '..')].some((base) => existsSync(join(base, t)))) bad.push(`${u.n}: ${t}`)
    }
  }
  assert.deepEqual(bad, [])
})
