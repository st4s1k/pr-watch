// usage --session: the units of the named sessions alone (queue.log's cost per session), not the Mac's total: each
// one's log and its agents' logs; two sessions at the same time each get their own sum; an unknown id is 0. A temp home
// with made-up transcripts: nothing real is read.
//   node --test runner/ts/tests/usagesession.test.mjs
import assert from 'node:assert/strict'
import { join } from 'node:path'
import { test } from 'node:test'
import { iso, usageCase, write } from './usagekit.mjs'

const reply = (n, output) => JSON.stringify({ timestamp: `2026-10-20T21:0${n}:00Z`, requestId: `r${n}`,
  message: { id: `m${n}`, model: 'claude-opus-5-5', usage: { output_tokens: output } } }) + '\n'

function sessions(it) {
  const c = usageCase(it)
  const root = join(c.d, '.claude', 'projects')
  write(join(root, 'clone-a', 'aaa.jsonl'), reply(1, 1000000))                           // 5 M units
  write(join(root, 'clone-a', 'aaa', 'subagents', 'agent-1.jsonl'), reply(2, 400000))    // 2 M
  write(join(root, 'clone-b', 'bbb.jsonl'), reply(3, 200000))                            // 1 M, at the same time
  return async (...sids) => (await c.run('--session', ...sids)).out.trim()
}

test('each session its own sum, with its agents', async (it) => {
  const cost = sessions(it)
  assert.equal(await cost('aaa'), '7.00 M units (2 replies)')
  assert.equal(await cost('bbb'), '1.00 M units (1 replies)')
})

test('several ids add up', async (it) => {
  assert.equal(await sessions(it)('aaa', 'bbb'), '8.00 M units (3 replies)')
})

test('no log, or an id that is no id, is zero', async (it) => {
  const cost = sessions(it)
  assert.equal(await cost('nope'), '0.00 M units (0 replies)')
  assert.equal(await cost('../clone-a/aaa'), '0.00 M units (0 replies)')
})

test('the biggest list has one row per session, its workflows and agents under it', async (it) => {
  const c = usageCase(it)
  const [root, at] = [join(c.d, '.claude', 'projects'), c.now - 3600e6]
  const log = (path, units) => write(join(root, path), JSON.stringify({ timestamp: iso(at), requestId: path,
    message: { id: path, model: 'claude-opus', usage: { output_tokens: units / 5 } } }) + '\n')
  log('clone-a/aaa.jsonl', 1e6)
  log('clone-a/aaa/workflows/wf_1/agent-1.jsonl', 2e6)
  log('clone-a/aaa/workflows/wf_2/agent-1.jsonl', 3e6)
  log('clone-a/aaa/subagents/agent-9.jsonl', 4e6)
  log('clone-b/bbb.jsonl', 500000)
  write(join(root, 'clone-a', 'aaa', 'custom-title.json'), { customTitle: 'my-sync' })
  const lines = (await c.run()).out.split('\n')
  const rows = lines.slice(lines.indexOf('biggest this week:') + 1).filter(Boolean)
  assert.equal(rows.length, 2)
  assert.equal(rows[0], '    10.0 M  my-sync · 5.0 M in 2 workflows · 4.0 M in 1 agent')
  assert.match(rows[1], /^ +0\.5 M {2}~?\/?.*session$/)
})
