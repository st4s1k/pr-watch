// The dev side's tools (runner/ts/tools/<name>.mjs, run as run-queue.sh <name>): cli.mjs runs a tool before it looks at
// the commands and parts, so no tool may take a command's or a part's name; each one exports main. And the ratchet's
// list (specs/ts-kept.txt) names only files that are there. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { COMMANDS } from '../commands.mjs'
import { PARTS } from '../parts.mjs'

const TS = fileURLToPath(new URL('..', import.meta.url))
const TOOLS = join(TS, 'tools')
const tools = readdirSync(TOOLS).filter((n) => n.endsWith('.mjs')).map((n) => n.slice(0, -4))

test('no tool takes the name of a run-queue.sh command or a part', () => {
  assert.deepEqual(tools.filter((n) => Object.hasOwn(COMMANDS, n) || Object.hasOwn(PARTS, n)), [])
})

test('each tool exports main', () => {
  const exportsMain = /export (async )?(function main|const main)\b|export \{[^}]*\bmain\b[^}]*\}/
  for (const n of tools) assert.match(readFileSync(join(TOOLS, n + '.mjs'), 'utf8'), exportsMain, n)
})

test('a wrong name says the usage, the tools in it, and exits 2', () => {
  const ran = spawnSync(process.execPath, ['--no-warnings', join(TS, 'cli.mjs'), 'no-such-thing'], { encoding: 'utf8' })
  assert.equal(ran.status, 2)
  assert.match(ran.stderr, /^usage: run-queue\.sh start/)
  assert.match(ran.stderr, /run-queue\.sh queuedir <ensure\|sync\|/)
  assert.match(ran.stderr, /run-queue\.sh help: what each does\n$/)
})

test('the kept Python of specs/ts-kept.txt is all there', () => {
  const repo = join(TS, '..', '..', '..')
  const kept = readFileSync(join(repo, 'dev', 'specs', 'ts-kept.txt'), 'utf8').split('\n').filter(Boolean)
  assert.equal(kept.length, 10)
  assert.deepEqual(kept.filter((p) => !existsSync(join(repo, p))), [])
})
