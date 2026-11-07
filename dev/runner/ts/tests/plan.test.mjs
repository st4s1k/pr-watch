// The plan session before a build and the one more build after a failed one (runner/ts/plan.ts) on a made-up world: an
// S item has no plan session; an M or larger item has one, its text in the build's task; a build that finds the plan
// wrong gets one more plan and build; a build that fails gets one more on Opus, high, in a clean folder, none when it
// ran on Opus already or ended on the limit, the network or a question; the plan sessions and failed builds named for
// the item's cost. Run by node's own test runner (devboard/check.sh runner).
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { NO_RESET } from '../limitwait.ts'
import { alreadyBuilt, cannotCheck, planAndBuild, planNote, planned, sizeOf, wrongPlan } from '../plan.ts'

// A made-up world: <ends>, each session's end in order ({ result, model, limited, offline }); <plan>: what the plan file
// holds; <fresh>: each answer of the folder's cleaning (none left: true)
function kit({ size = 'M', ends = [], plan = 'THE PLAN', fresh = [] } = {}) {
  const w = { said: [], calls: [], steps: [], files: new Map() }
  w.say = (line) => w.said.push(line)
  w.read = (path) => (path === '/s/plan.md' ? plan : '')
  w.planFile = (slug) => `/s/${slug}.md`.replace('/s/x.md', '/s/plan.md')
  w.session = async (task, label, opts = {}) => {
    w.calls.push({ task, label, opts: { ...opts, plans: [...(opts.plans ?? [])], before: [...(opts.before ?? [])] } })
    const n = w.calls.length
    return { result: '', answer: `/t/sessions/${n}-${label}.txt`, limited: false, offline: false, login: false, credit: false, limitWait: NO_RESET,
      model: label === 'plan' ? 'opus' : 'sonnet', ...ends.shift() }
  }
  w.run = {
    slug: 'x', size,
    planTask: (file, wrong) => `PLAN ${file} ${wrong}`,
    buildTask: (text) => `BUILD ${text}`,
    fresh: (first) => (w.steps.push(`fresh ${first}`), fresh.shift() ?? true),
    stage: (note) => w.steps.push(note),
  }
  return w
}

const ready = { result: 'READY abc item' }
const labels = (w) => w.calls.map((c) => c.label)

test('an S item has no plan session: it builds at once, its size told to the session', async () => {
  const w = kit({ size: 'S', ends: [ready] })
  const end = await planAndBuild(w, w.run)
  assert.equal(end.result, 'READY abc item')
  assert.deepEqual(labels(w), ['build'])
  assert.deepEqual(w.calls[0].opts, { size: 'S', plans: [], before: [] })
  assert.equal(w.calls[0].task, 'BUILD ')
  assert.deepEqual(w.steps, ['fresh true', 'building'])
})

test('an M item: the plan session first, its text in the build, the plan named for the build\'s cost', async () => {
  const w = kit({ ends: [{ result: 'READY /s/plan.md' }, ready] })
  const end = await planAndBuild(w, w.run)
  assert.equal(end.result, 'READY abc item')
  assert.deepEqual(labels(w), ['plan', 'build'])
  assert.equal(w.calls[0].task, 'PLAN /s/plan.md ')
  assert.equal(w.calls[1].task, 'BUILD THE PLAN')
  assert.deepEqual(w.calls[1].opts, { size: 'M', plans: ['1-plan.txt'], before: [] })
  assert.deepEqual(w.steps, ['fresh true', 'planning', 'building'])
})

test('a size not known plans too; only S does not', () => {
  assert.deepEqual(['S', 'M', 'L', 'XL', ''].map(planned), [false, true, true, true, true])
  assert.equal(sizeOf('3. **A title, with words.** *(XL · feature)* more'), 'XL')
  assert.equal(sizeOf('1. **No tag.**'), '')
  assert.equal(sizeOf('2. **A title that runs\n   onto a second line.**\n   *(S · bug)* The rest.'), 'S')
})

test('no plan came (FAILED, or an empty file): the build goes on without one, said', async () => {
  for (const [made, plan] of [[{ result: 'FAILED x · no' }, 'THE PLAN'], [{ result: 'READY /s/plan.md' }, '  \n']]) {
    const w = kit({ ends: [made, ready], plan })
    await planAndBuild(w, w.run)
    assert.deepEqual(labels(w), ['plan', 'build'])
    assert.equal(w.calls[1].task, 'BUILD ')
    assert.ok(w.said.includes('  no plan came: the build goes on without one'))
  }
})

test('a plan session stopped by the limit or the network: no build, its end back', async () => {
  for (const made of [{ limited: true }, { offline: true }, { login: true }, { credit: true }]) {
    const w = kit({ ends: [made] })
    const end = await planAndBuild(w, w.run)
    assert.deepEqual(labels(w), ['plan'])
    assert.equal(end.limited || end.offline || end.login || end.credit, true)
  }
})

test('a plan session that asks the maintainer something made no plan: the build goes on and asks it itself', async () => {
  const w = kit({ ends: [{ result: 'WAITING x · which look?' }, { result: 'WAITING x · which look?' }] })
  const end = await planAndBuild(w, w.run)
  assert.deepEqual(labels(w), ['plan', 'build'])
  assert.equal(w.calls[1].task, 'BUILD ')
  assert.equal(end.result, 'WAITING x · which look?')                    // the build's own end, as for any build
})

test('the build finds the plan wrong: one more plan with its words, one more build; the first build named for the cost', async () => {
  const w = kit({ ends: [{ result: 'READY /s/plan.md' }, { result: 'FAILED x · plan wrong: no such function' },
    { result: 'READY /s/plan.md' }, ready] })
  const end = await planAndBuild(w, w.run)
  assert.equal(end.result, 'READY abc item')
  assert.deepEqual(labels(w), ['plan', 'build', 'plan', 'build'])
  assert.equal(w.calls[2].task, 'PLAN /s/plan.md no such function')
  assert.deepEqual(w.calls[3].opts, { size: 'M', plans: ['1-plan.txt', '3-plan.txt'], before: ['2-build.txt'] })
  assert.deepEqual(w.steps, ['fresh true', 'planning', 'building', 'fresh false', 'planning', 'building'])
})

test('a second plan wrong: the build on Opus, high, with no plan; nothing goes round again', async () => {
  const wrong = { result: 'FAILED x · plan wrong: still no' }
  const w = kit({ ends: [{ result: 'READY /s/plan.md' }, wrong, { result: 'READY /s/plan.md' }, wrong, ready] })
  const end = await planAndBuild(w, w.run)
  assert.equal(end.result, 'READY abc item')
  assert.deepEqual(labels(w), ['plan', 'build', 'plan', 'build', 'build'])
  assert.equal(w.calls[4].task, 'BUILD ')
  assert.equal(w.calls[4].opts.retry, true)
})

test('a failed build gets one more on Opus, high, fresh; its end is the answer, whatever it says', async () => {
  for (const failed of [{ result: 'FAILED x · tests red' }, { result: '' }, { result: 'PARKED the look is open' }]) {
    const w = kit({ size: 'S', ends: [failed, { result: 'FAILED x · again' }] })
    const end = await planAndBuild(w, w.run)
    assert.deepEqual(labels(w), ['build', 'build'])
    assert.deepEqual(w.calls[1].opts, { size: 'S', retry: true, plans: [], before: ['1-build.txt'] })
    assert.equal(end.result, 'FAILED x · again')
    assert.deepEqual(w.steps, ['fresh true', 'building', 'fresh false', 'building again'])
    assert.ok(w.said.includes('  the build did not finish: one more, on Opus, high'))
  }
})

test('the retry keeps the plan; no retry after READY, a question, the limit or the network, or when the build ran on Opus', async () => {
  const w = kit({ ends: [{ result: 'READY /s/plan.md' }, { result: 'FAILED x · red' }, ready] })
  await planAndBuild(w, w.run)
  assert.equal(w.calls[2].task, 'BUILD THE PLAN')
  for (const done of [ready, { result: 'WAITING x · q' }, { limited: true }, { offline: true }, { login: true },
    { result: 'FAILED x · red', model: 'opus' }]) {
    const one = kit({ size: 'S', ends: [done] })
    await planAndBuild(one, one.run)
    assert.deepEqual(labels(one), ['build'], JSON.stringify(done))
  }
})

test('no folder: null, before the plan or before the retry', async () => {
  const none = kit({ fresh: [false] })
  assert.equal(await planAndBuild(none, none.run), null)
  assert.deepEqual(none.calls, [])
  const late = kit({ size: 'S', ends: [{ result: '' }], fresh: [true, false] })
  assert.equal(await planAndBuild(late, late.run), null)
  assert.deepEqual(labels(late), ['build'])
})

test('the plan note: the plan and how a lane says a plan is wrong; the words after "plan wrong:" are the why', () => {
  assert.match(planNote('THE PLAN', 'PARKED '), /end PARKED plan wrong: <why, in one line>\. The plan:\n\nTHE PLAN$/)
  assert.equal(wrongPlan('FAILED x · plan wrong: no such file  '), 'no such file')
  assert.equal(wrongPlan('PARKED plan wrong: a test cannot fail'), 'a test cannot fail')
  assert.equal(wrongPlan('FAILED x · tests red'), '')
})

test('a build that ends on the API credit: no Opus retry, no fresh folder; its end goes back to the lane', async () => {
  const w = kit({ size: 'S', ends: [{ result: '', credit: true, model: 'sonnet' }] })
  const end = await planAndBuild(w, w.run)
  assert.deepEqual(labels(w), ['build'])
  assert.equal(end.credit, true)
  assert.deepEqual(w.steps, ['fresh true', 'building'])
})

test('a build that cannot check here gets no second session; its end is the answer', async () => {
  const w = kit({ size: 'S', ends: [{ result: 'FAILED x · cannot check here: needs WebKit' }, ready] })
  const end = await planAndBuild(w, w.run)
  assert.deepEqual(labels(w), ['build'])
  assert.equal(end.result, 'FAILED x · cannot check here: needs WebKit')
  assert.equal(cannotCheck(end.result), 'needs WebKit')
  assert.equal(cannotCheck('FAILED x · red'), '')
})

test('a build that finds its item already in the base gets no second session', async () => {
  const w = kit({ size: 'S', ends: [{ result: 'FAILED x · already fixed at base 50337ed85, nothing left to build' }, ready] })
  const end = await planAndBuild(w, w.run)
  assert.deepEqual(labels(w), ['build'])
  assert.equal(alreadyBuilt(end.result), true)
  assert.equal(alreadyBuilt('FAILED x · red'), false)
})

test('a Refactor item (noPlan) has no plan session whatever its size (the maintainer, 2026-10-30)', async () => {
  const w = kit({ size: 'L', ends: [ready] })
  w.run.noPlan = true
  await planAndBuild(w, w.run)
  assert.deepEqual(labels(w), ['build'])
  assert.deepEqual(w.calls[0].opts, { size: 'L', plans: [], before: [] })
})
