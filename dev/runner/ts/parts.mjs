// The runner's parts one by one, by node (node runner/ts/cli.mjs <part> <args>): for a hand run and the tests; the
// runner itself runs them inside its commands (commands.mjs). Each: its arguments as its usage says them (<needed>,
// [not needed]); run gives its exit status (none: 0).
import { writeFileSync } from 'node:fs'
import { failedLines } from '../../devboard/hooks/reader/failedtests.ts'
import { queueFlakes } from './bugitems.ts'
import { saveWorld } from './buildworld.mjs'
import { docsDay } from './docsweep.ts'
import { docsWorld } from './docsweepworld.mjs'
import { groomOn } from './groom.ts'
import { groomWorld } from './groomworld.mjs'
import { hold } from './hold.ts'
import { saveQueue } from './inbox.ts'
import { lockWorld } from './lockworld.mjs'
import { endLines, session } from './session.ts'
import { sessionWorld } from './sessionworld.mjs'
import { isTestsJobStep, TESTS_JOB_STEPS } from './testsjob.ts'
import { replay } from './rebase.ts'
import { shipWorld } from './shipworld.mjs'
import { nap, ready } from './waits.ts'
import { waitsWorld } from './waitsworld.mjs'
import { lookOnce } from './watchdog.ts'
import { watchWorld } from './watchworld.mjs'
import { bugWorld, folders, logLines, testsState } from './world.mjs'

const f = folders()

// A value its usage names that is not one of them: said how, exit status 2
const wrong = (usage) => {
  console.error(`usage: node cli.mjs ${usage}`)
  return 2
}

const STEPS = `tests-state <file> <${TESTS_JOB_STEPS.join('|')}> [tag] [detail]`

export const PARTS = {
  'tests-state': { args: '<file> <step> [tag] [detail]', run: ([file, step, tag = '', detail = '']) => {
    if (!isTestsJobStep(step)) return wrong(STEPS)  // tests-job.json after that step of the tests job
    testsState(file, step, tag, detail)
  } },
  'queue-flakes': { args: '<sha> <suite log>', run: ([sha, log]) => {   // each test that passed in the rerun: flaky.log,
    queueFlakes(bugWorld(f), sha, failedLines(logLines(log)))           // a bug item
  } },
  session: { args: '<label> <folder> <end file> <prompt>', run: async ([label, folder, end, prompt]) => {
    writeFileSync(end, endLines(await session(sessionWorld(f, folder, end), prompt, label)))   // one Claude session
  } },                                              // in that folder; its end in that file
  ready: { args: '[file]', run: ([file = '']) => {   // returns once a Claude session may start, or that file came
    ready(waitsWorld(f), file, f.held)
  } },
  nap: { args: '<seconds> [file]', run: ([seconds, file = '']) => {   // sleeps; that file ends it early
    if (!/^\d+$/.test(seconds)) return wrong('nap <seconds> [file]')
    nap(waitsWorld(f), Number(seconds), file)
  } },
  hold: { args: '<lock folder> <pid> [what]', run: ([lock, pid, what = 'step by hand']) => {   // returns once that
    hold(lockWorld(f), lock, pid, { who: f.who, what, then: `takes its ${what}` })   // lock is held for that pid
  } },
  groom: { args: '<queues|tools>', run: async ([scope]) => {   // the groom session for what is wanted (nothing
    if (scope !== 'queues' && scope !== 'tools') return wrong('groom <queues|tools>')   // wanted: none)
    await groomOn(groomWorld(f, scope), '', [])
  } },
  'docs-day': { args: '', run: async () => {      // the daily docs sweep, when a day went by
    await docsDay(docsWorld(f))
  } },
  replay: { args: '<folder> <sha> <onto> <from>', run: async ([dir, sha, onto, from]) => {   // <from>..<sha> onto
    const moved = await replay(shipWorld(f), dir, sha, onto, from)   // <onto>, checked out in that folder: its new sha
    console.log(moved || 'failed')
    return moved ? 0 : 1
  } },
  'fix-tree': { args: '<sha>', run: ([sha]) => (shipWorld(f).fixTree(sha) ? 0 : 1) },   // the fix folder clean at <sha>
  'watch-look': { args: '', run: async () => {    // the watchdog's look at every lane, once (a doctor when it finds
    await lookOnce(watchWorld(f))                   // trouble)
  } },
  'save-queue': { args: '<sha>', run: ([sha]) => {   // that base pushed when it is one WORK.md-only commit on main
    saveQueue(saveWorld(f), sha)
  } },
}
