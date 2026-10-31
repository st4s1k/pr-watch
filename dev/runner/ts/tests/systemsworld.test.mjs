// What the three systems' check does once a run ends (runner/ts/systemsworld.mjs, afterRun), through a fake gh call: the
// log of a failed job is read before a run that is not done is cancelled, so a Linux failure keeps its log when Windows
// gives no answer. No test pushes or runs gh.
//   node --no-warnings --test runner/ts/tests/systemsworld.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { afterRun } from '../systemsworld.mjs'

// A fake gh: the jobs it lists, and every call it got (the args, without the seconds)
function fake(jobs) {
  const calls = []
  const call = (seconds, ...args) => {
    calls.push(args.join(' '))
    return { stdout: args.includes('--json') ? JSON.stringify({ jobs }) : '' }
  }
  return { call, calls }
}

test('a failed linux job keeps its log when windows gives no answer, read before the run is cancelled', () => {
  const { call, calls } = fake([
    { name: 'linux', status: 'completed', conclusion: 'failure', databaseId: 7 },
    { name: 'macos', status: 'completed', conclusion: 'success', databaseId: 8 },
    { name: 'windows', status: 'queued', conclusion: '', databaseId: 9 },
  ])
  const answer = afterRun(call, '41')
  assert.deepEqual(answer, { windows: '', linux: 'failure', macos: 'success' })
  assert.deepEqual(calls.slice(1), [
    'run view --job 7 --repo st4s1k/pr-watch --log-failed',
    'run cancel 41 --repo st4s1k/pr-watch',
  ])
})

test('three green jobs read no log and cancel nothing', () => {
  const { call, calls } = fake(['windows', 'linux', 'macos'].map((name, i) => ({ name, status: 'completed', conclusion: 'success', databaseId: i })))
  assert.deepEqual(afterRun(call, '41'), { windows: 'success', linux: 'success', macos: 'success' })
  assert.equal(calls.length, 1)
})
