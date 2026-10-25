// Each runner's source and the two master switches (runner/ts/sources.mjs, tools/settings.mjs, apikey.mjs): a pick is
// kept per runner, a pick counts only while its master switch is on, the credit running out turns the API pick into the
// subscription. Made-up folders only.
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { creditUsedUp } from '../apikey.mjs'
import { setCloud, setSource } from '../sources.mjs'
import { settingsAt } from '../tools/settings.mjs'
import { tempDir } from './tempdir.mjs'

const root = (it) => {
  const t = tempDir(it, 'sources')
  mkdirSync(join(t, 'state'))
  return t
}
const source = (t, lane) => settingsAt(t, [lane, '--source'])
const picks = (t) => JSON.parse(readFileSync(join(t, 'state', 'sessions.json'), 'utf8'))

test('setSource keeps each runner\'s pick and leaves the other lanes alone', (it) => {
  const t = root(it)
  setSource(t, 'bugs', 'api')
  setSource(t, 'tools', 'cloud')
  assert.deepEqual(['', 'bugs', 'testfix', 'tools'].map((l) => picks(t)[l].source), ['api', 'api', 'api', 'cloud'])
  setSource(t, '', 'subscription')
  assert.deepEqual(['', 'bugs', 'tools'].map((l) => picks(t)[l].source), ['subscription', 'api', 'cloud'])
})

test('with api-key.on a runner on the API credit says api, one on the subscription says subscription', (it) => {
  const t = root(it)
  setSource(t, 'bugs', 'api')
  setSource(t, 'tools', 'subscription')
  assert.equal(source(t, 'bugs'), 'subscription')           // the master switch is off
  writeFileSync(join(t, 'state', 'api-key.on'), 'x')
  assert.deepEqual([source(t, 'bugs'), source(t, 'tools')], ['api', 'subscription'])
})

test('the credit running out turns the API runner\'s source to the subscription', (it) => {
  const t = root(it)
  setSource(t, 'bugs', 'api')
  writeFileSync(join(t, 'state', 'api-key.on'), 'x')
  assert.equal(source(t, 'bugs'), 'api')
  assert.equal(creditUsedUp(join(t, 'state')), true)
  assert.equal(source(t, 'bugs'), 'subscription')
  assert.equal(picks(t).bugs.source, 'api')                  // the pick stays
})

test('setCloud on puts cloud.on, off takes it away', (it) => {
  const t = root(it)
  const flag = join(t, 'state', 'cloud.on')
  setCloud(join(t, 'state'), true)
  assert.ok(existsSync(flag))
  setCloud(join(t, 'state'), false)
  assert.equal(existsSync(flag), false)
})

test('run-queue.sh source and cloud: "runner" is the feature runner\'s lane; a wrong word writes nothing', async (it) => {
  const t = root(it)
  const run = async (tool, args) => {
    const before = process.env.PR_WATCH_TOOLS
    process.env.PR_WATCH_TOOLS = t
    try {
      return await import(`../tools/${tool}.mjs`).then((m) => m.main(args))
    } finally {
      if (before === undefined) delete process.env.PR_WATCH_TOOLS
      else process.env.PR_WATCH_TOOLS = before
    }
  }
  await run('source', ['runner', 'cloud'])
  assert.equal(picks(t)[''].source, 'cloud')
  await run('cloud', ['on'])
  assert.ok(existsSync(join(t, 'state', 'cloud.on')))
  for (const bad of [['x', 'api'], ['bugs', 'x'], ['bugs'], []]) await assert.rejects(() => run('source', bad), /usage/)
  await assert.rejects(() => run('cloud', ['maybe']), /usage/)
  assert.deepEqual(['', 'bugs', 'tools'].map((l) => picks(t)[l].source), ['cloud', 'api', 'api'])   // nothing else written
})
