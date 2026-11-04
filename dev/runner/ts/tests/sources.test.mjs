// Each runner's source and the two master switches (runner/ts/sources.mjs, tools/settings.mjs, apikey.mjs): a pick is
// kept per runner, a pick counts only while its master switch is on, the credit running out turns the API pick into the
// subscription. Made-up folders only.
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { execFile } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { agyReady, missed, noMiss, rest, setAntigravity } from '../antigravity.mjs'
import { creditUsedUp } from '../apikey.mjs'
import { setSource } from '../sources.mjs'
import { agyOnAt, settingsAt } from '../tools/settings.mjs'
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
  setSource(t, 'tools', 'antigravity')
  assert.deepEqual(['', 'bugs', 'testfix', 'tools'].map((l) => picks(t)[l].source), ['api', 'api', 'api', 'antigravity'])
  setSource(t, '', 'subscription')
  assert.deepEqual(['', 'bugs', 'tools'].map((l) => picks(t)[l].source), ['subscription', 'api', 'antigravity'])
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

test('Antigravity: every runner can pick it; it runs with antigravity.on and no wait ahead, else the subscription', (it) => {
  const t = root(it)
  const state = join(t, 'state')
  for (const lane of ['', 'bugs', 'testfix', 'tools']) setSource(t, lane, 'antigravity')
  assert.deepEqual(['', 'bugs', 'testfix', 'tools'].map((l) => source(t, l)), Array(4).fill('subscription'))   // switch off
  setAntigravity(state, true)
  assert.deepEqual(['', 'bugs', 'testfix', 'tools'].map((l) => source(t, l)), Array(4).fill('antigravity'))
  rest(state, Date.now() / 1000 + 3600)                                    // a wait ahead
  assert.equal(source(t, 'tools'), 'subscription')
  rest(state, Date.now() / 1000 - 60, new Date(0))                         // later wins: the one ahead stays
  assert.ok(readFileSync(join(state, 'antigravity-until'), 'utf8').trim() > Date.now() / 1000)
  writeFileSync(join(state, 'antigravity-until'), `${Math.round(Date.now() / 1000) - 60}\n`)   // the wait passed
  assert.equal(source(t, 'tools'), 'antigravity')
  assert.ok(agyReady(state, new Date()))
})

test('agyOnAt: on only while the lane picked Antigravity, the switch is on and no refusal wait runs', (it) => {
  const t = root(it)
  const state = join(t, 'state')
  setSource(t, 'tools', 'antigravity')
  setSource(t, 'bugs', 'api')
  assert.equal(agyOnAt(t, 'tools'), false)                     // the switch is off
  setAntigravity(state, true)
  assert.deepEqual([agyOnAt(t, 'tools'), agyOnAt(t, 'bugs')], [true, false])
  rest(state, Date.now() / 1000 + 600)                         // a refusal wait runs
  assert.equal(agyOnAt(t, 'tools'), false)
})

test('rest says whether it began a wait; pressing on clears the wait and the misses', (it) => {
  const state = join(root(it), 'state')
  const now = new Date()
  assert.equal(rest(state, now.getTime() / 1000 + 100, now), true)         // the first: tell once
  assert.equal(rest(state, now.getTime() / 1000 + 50, now), false)         // one is ahead already
  assert.equal(Number(readFileSync(join(state, 'antigravity-until'), 'utf8')), Math.round(now.getTime() / 1000 + 100))
  assert.deepEqual([missed(state), missed(state)], [1, 2])
  setAntigravity(state, true)
  assert.equal(existsSync(join(state, 'antigravity-until')), false)
  assert.equal(missed(state), 1)                                            // the count began again
  noMiss(state)
  assert.equal(existsSync(join(state, 'antigravity-misses')), false)
  setAntigravity(state, false)
  assert.equal(existsSync(join(state, 'antigravity.on')), false)
})

test('run-queue.sh source: "runner" is the feature runner\'s lane; a wrong word writes nothing', async (it) => {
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
  await run('source', ['runner', 'api'])
  assert.equal(picks(t)[''].source, 'api')
  await run('source', ['tools', 'antigravity'])
  setAntigravity(join(t, 'state'), true)                // the switch is the devboard's now (Rust: cmds/switches.rs)
  assert.ok(existsSync(join(t, 'state', 'antigravity.on')))
  assert.equal(picks(t).tools.source, 'antigravity')
  await run('source', ['tools', 'api'])
  for (const bad of [['x', 'api'], ['bugs', 'x'], ['bugs'], []]) await assert.rejects(() => run('source', bad), /usage/)
  await assert.rejects(() => run('source', ['runner', 'cloud']), /usage/)       // the cloud left the sources
  assert.deepEqual(['', 'bugs', 'tools'].map((l) => picks(t)[l].source), ['api', 'api', 'api'])   // nothing else written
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
    writeFileSync(file, JSON.stringify({ tools: { source: 'antigravity' } }))   // that writer's result, then it lets go
    rmSync(file + '.lock', { recursive: true })
  }, 300)
  await writer(t, 'bugs', 'workflows', 'true')
  assert.deepEqual([picks(t).bugs.workflows, picks(t).tools.source], [true, 'antigravity'])   // the newest file, plus the change
})
