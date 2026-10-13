// The ship beside the next build (runner/ts/buildworld.mjs's shipBeside), on a fake part: its answer; node failing
// before an answer said once and started again; a wrong call not started again; no node: no answer, the runner stops.
// The loop around it: buildloop.test.mjs; for real: devboard/tests/test_buildloop.py. Run by node's own test runner
// (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { shipBeside } from '../buildworld.mjs'

// A fake cli.mjs: each call takes the next step of $SHIP_PLAN ("fail": an error before any answer, "wrong": exit 2,
// "args": its sha and title as the answer, else that answer) written in its answer file; its calls in $SHIP_CALLS
const FAKE = `import { appendFileSync, readFileSync, writeFileSync } from 'node:fs'
const calls = process.env.SHIP_CALLS
appendFileSync(calls, process.argv.slice(2, 4).join(' ') + '\\n')
const step = process.env.SHIP_PLAN.split(',')[readFileSync(calls, 'utf8').trim().split('\\n').length - 1]
if (step === 'fail') throw new Error('boom')
if (step === 'wrong') process.exit(2)
const [sha, end, title] = process.argv.slice(3)
writeFileSync(end, (step === 'args' ? sha + ' ' + title : step) + '\\n')
`

async function ship(plan, how = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'shipbeside.'))
  const cli = join(dir, 'cli.mjs')
  writeFileSync(cli, FAKE)
  process.env.SHIP_PLAN = plan
  process.env.SHIP_CALLS = join(dir, 'calls')
  const said = []
  try {
    const answer = await shipBeside((line) => said.push(line), 'sha1', 'First item.',
      { node: process.execPath, cli, again: 0, ...how })
    return { answer, said }
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

test("the ship's answer, from ship <sha> <answer file> <title>", async () => {
  assert.deepEqual(await ship('parked'), { answer: 'parked', said: [] })
  assert.deepEqual(await ship('args'), { answer: 'sha1 First item.', said: [] })
})

test('node failing before an answer: said once, started again, then its answer', async () => {
  const { answer, said } = await ship('fail,fail,shipped')
  assert.equal(answer, 'shipped')
  assert.deepEqual(said, ['  ship failed in node (1): Error: boom'])
})

test('a wrong call is not started again; no node: said, no answer (the runner stops)', async () => {
  assert.deepEqual(await ship('wrong,shipped'), { answer: '', said: [] })
  assert.deepEqual(await ship('shipped', { node: '/nowhere/node' }), { answer: '', said: ['  ship: no node at /nowhere/node any more'] })
})
