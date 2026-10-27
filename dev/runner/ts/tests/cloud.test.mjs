// An item built in a cloud session (runner/ts/cloud.ts), in the tools runner (toolsloop.ts) on a made-up world: the
// setting off builds here as before; on, `claude --cloud` starts and the runner waits for its branch cloud/<slug>; a
// branch that merges cleanly is checked here and landed, one that is behind main is rebased and checked, one that fails
// the check gets the fix session and parks as a local build does; a cloud session that cannot start, a branch that
// does not come in time, or one git cannot take: the item builds here, queue.log says why in one line. Nothing starts
// a real cloud session. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { CLOUD_LOOK, CLOUD_WAIT, cloudBranch, cloudPrompt, parkedSays, startedOf } from '../cloud.ts'
import { buildItem } from '../toolsloop.ts'
import { toolsKit } from './toolskit.mjs'

const ITEM = 'First item.'
const SMALL = `1. **${ITEM}** *(S · bug)*`
const LINK = 'https://claude.ai/code/session_01abc'
const CLOUD = 'cloud/first-item'

// The made-up world with the cloud setting on; its branch on origin after <looks> looks (the first look: the free name)
const cloudKit = (looks = 1) => {
  const w = toolsKit()
  w.cloud = true
  w.branch = 'tools/first-item'                    // the fresh worktree's branch
  w.remote = { [CLOUD]: ['', ...Array(looks - 1).fill(''), 'c10ud00000'] }
  return w
}

test('what claude --cloud printed: its session link; else the first line it said, or its exit status', () => {
  assert.deepEqual(startedOf(`Created cloud session: abc\n${LINK}\n`, 0), { link: LINK, why: '' })
  assert.deepEqual(startedOf('\n  error: not logged in\nmore\n', 1), { link: '', why: 'error: not logged in' })
  assert.deepEqual(startedOf('', 2), { link: '', why: 'claude --cloud exited 2' })
  assert.deepEqual(startedOf('', null), { link: '', why: 'claude --cloud exited by a signal' })
  assert.equal(startedOf(`${LINK}\n`, 1).link, LINK)                            // a link, then a failure: it runs
})

test('its branch: cloud/<slug>, the next free one when origin has it; its task: the build prompt, the note, the item', () => {
  assert.equal(cloudBranch({ remoteSha: () => '' }, ITEM), CLOUD)
  assert.equal(cloudBranch({ remoteSha: (b) => (b === CLOUD ? 'old0000000' : '') }, ITEM), `${CLOUD}-2`)
  assert.equal(cloudPrompt('Never touch {TOOLS} itself.\n\n', 'Push {BRANCH} once; {BRANCH} only.\n', CLOUD, ITEM),
    `Never touch the Mac's live folder itself.\n\nPush ${CLOUD} once; ${CLOUD} only.\n\nYour item: ${ITEM}`)
  assert.equal(parkedSays('PARKED the look is not settled'), 'the look is not settled')
  assert.equal(parkedSays('PARKED: no room'), 'no room')
  assert.equal(parkedSays('PARKED'), 'it parked, no reason given')
  assert.equal(parkedSays('First item.'), '')
})

test('the setting off: built here as before, no cloud session', async () => {
  const w = toolsKit()
  w.sessions = [{ result: 'READY abc x' }]
  assert.equal(await buildItem(w, ITEM, SMALL), 'built')
  assert.ok(!w.steps.includes('start cloud'))
  assert.ok(w.steps.includes('session build') && w.steps.includes('push'))
})

test('a cloud branch that merges cleanly: taken into the item\'s branch, checked here, landed; its origin branch deleted', async () => {
  const w = cloudKit(3)
  assert.equal(await buildItem(w, ITEM, SMALL), 'built')
  assert.deepEqual(w.steps.slice(0, 4), ['fresh tree tools/first-item', 'start cloud', `take ${CLOUD}`, 'check'])
  assert.ok(!w.steps.includes('session build'))                                 // no session here
  assert.ok(w.steps.indexOf('push') < w.steps.indexOf(`drop ${CLOUD}`))
  assert.equal(w.steps.at(-1), `drop ${CLOUD}`)
  assert.equal(w.tasks[0], `PROMPT\n\nCLOUD ${CLOUD}\n\nYour item: ${ITEM}`)
  assert.equal(w.slept, 3 * CLOUD_LOOK)
  assert.ok(w.flights.includes(`build --note building in the cloud --link ${LINK}`))   // the board's In flight
  assert.ok(w.said.includes(`  building in the cloud: ${LINK} (its branch: ${CLOUD})`))
  assert.ok(w.said.includes(`  the cloud session pushed ${CLOUD} at c10ud00`))
})

test('a cloud branch behind main is brought to main and checked again; one that clashes parks as a local build does', async () => {
  const w = cloudKit()
  w.onMainNow = false
  await buildItem(w, ITEM, SMALL)
  assert.ok(w.steps.indexOf('rebase') < w.steps.indexOf('check'))
  assert.ok(w.steps.includes('push'))
  const c = cloudKit()
  c.itemFile = '/t/queue/tools/first-item.item'
  c.onMainNow = false
  c.clash = ['runner/x.ts']
  await buildItem(c, ITEM, SMALL)
  assert.ok(c.steps.includes('queue parked First item. · it clashes with main (runner/x.ts): rebase it by hand; its branch: ' +
    'tools/first-item'))
  assert.ok(!c.steps.includes('check') && !c.steps.includes('push'))
  assert.equal(c.steps.at(-1), `drop ${CLOUD}`)
})

test('a cloud branch that fails the check gets the fix session here, and parks as a local build does', async () => {
  const w = cloudKit()
  w.itemFile = '/t/queue/tools/first-item.item'
  w.checks = [false]
  w.sessions = [{ result: 'PARKED the fix needs a choice' }]
  await buildItem(w, ITEM, SMALL)
  assert.deepEqual(w.steps.filter((s) => s.startsWith('session')), ['session fix'])
  assert.ok(w.steps.includes('queue parked First item. · the fix session says: the fix needs a choice; its branch: ' +
    'tools/first-item'))
  assert.ok(!w.steps.some((s) => s.startsWith('queue done')))                  // its park only, never the item
})

test('a cloud session that parked: its words park the item, no check', async () => {
  const w = cloudKit()
  w.itemFile = '/t/queue/tools/first-item.item'
  w.cloudSubject = 'PARKED the look is not settled'
  await buildItem(w, ITEM, SMALL)
  assert.ok(w.steps.includes('queue parked First item. · the cloud session says: the look is not settled; its branch: ' +
    'tools/first-item'))
  assert.ok(!w.steps.includes('check'))
})

test('a cloud session that cannot start: built here, why in one queue.log line', async () => {
  const w = cloudKit()
  w.started = { link: '', why: 'error: not logged in' }
  w.sessions = [{ result: 'READY abc x' }]
  await buildItem(w, ITEM, SMALL)
  assert.ok(w.said.includes('  no cloud session (error: not logged in): the item builds here'))
  assert.deepEqual(w.steps.slice(0, 3), ['fresh tree tools/first-item', 'start cloud', 'session build'])
  assert.ok(w.flights.includes('build --note building here'))
  assert.ok(w.steps.includes('push') && !w.steps.some((s) => s.startsWith('drop cloud')))
})

test('a cloud branch that does not come in time, or that git cannot take: built here, why said', async () => {
  const w = cloudKit()
  w.remote = {}
  w.sessions = [{ result: 'READY abc x' }]
  await buildItem(w, ITEM, SMALL)
  assert.equal(w.slept, CLOUD_WAIT)
  assert.ok(w.said.includes(`  the cloud session's branch ${CLOUD} did not come in 3 h: the item builds here`))
  assert.ok(w.steps.includes('session build') && w.steps.includes('push'))
  const t = cloudKit()
  t.taken = false
  t.sessions = [{ result: 'READY abc x' }]
  await buildItem(t, ITEM, SMALL)
  assert.ok(t.said.includes(`  could not take ${CLOUD} into tools/first-item (see queue.log): the item builds here`))
  assert.ok(t.steps.includes('session build'))
  assert.ok(t.steps.indexOf(`drop ${CLOUD}`) < t.steps.indexOf('session build'))   // its branch not left on origin
})
