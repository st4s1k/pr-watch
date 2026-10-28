// Each runner's source and the two master switches (runner/ts/sources.mjs, tools/settings.mjs, apikey.mjs): a pick is
// kept per runner, a pick counts only while its master switch is on, the credit running out turns the API pick into the
// subscription. Made-up folders only.
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { execFile } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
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

// setSetting in a node of its own (a second writer, as the board's presses and the runner are)
const writer = (t, lane, part, value) => new Promise((ok, bad) => {
  const url = new URL('../settingwrite.mjs', import.meta.url).href
  const code = `import(${JSON.stringify(url)}).then((m) => m.setSetting(...${JSON.stringify([t, lane, part, value])}))`
  execFile(process.execPath, ['--input-type=module', '-e', code], (err) => (err ? bad(err) : ok()))
})

test('two changes to different keys at almost the same time both land', async (it) => {
  const t = root(it)
  const jobs = []
  for (let i = 0; i < 6; i++) jobs.push(writer(t, 'bugs', 'build.model', 'm' + i), writer(t, 'tools', 'build.effort', 'high'), writer(t, '', 'workflows', 'true'))
  await Promise.all(jobs)
  const all = picks(t)
  assert.deepEqual([all.bugs.build.model.startsWith('m'), all.tools.build.effort, all[''].workflows], [true, 'high', true])
})

test('a write while another holds the lock waits, then applies on the newest file', async (it) => {
  const t = root(it)
  const file = join(t, 'state', 'sessions.json')
  mkdirSync(file + '.lock')                                 // another writer holds it
  setTimeout(() => {
    writeFileSync(file, JSON.stringify({ tools: { source: 'cloud' } }))   // that writer's result, then it lets go
    rmSync(file + '.lock', { recursive: true })
  }, 300)
  await writer(t, 'bugs', 'workflows', 'true')
  assert.deepEqual([picks(t).bugs.workflows, picks(t).tools.source], [true, 'cloud'])   // the newest file, plus the change
})
