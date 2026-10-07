// The runner's parts in TypeScript, by node: the files they read and write (world.mjs), then the part itself
// (runner/ts/*.ts, pure). The runners call it through ts (runner/ts.sh):
//   node cli.mjs tests-state <file> <state> [tag] [detail]   tests-job.json after that step of the tests job
//   node cli.mjs queue-bugs <tag> <suite log>     each test that fails alone too: a bug item (at most 8)
//   node cli.mjs queue-flakes <sha> <suite log>   each test that passed alone: flaky.log, a bug item
//   node cli.mjs tests-job                        the tests job, until Stop: the full suite on each new release tag
//   node cli.mjs session <label> <folder> <end file> <prompt>   one Claude session in that folder; its end in that file
//   node cli.mjs ready [file]                     returns once a Claude session may start, or that file came
//   node cli.mjs nap <seconds> [file]             sleeps; that file ends it early
//   node cli.mjs hold <lock folder> <pid>         returns once that lock is held for that pid
//   node cli.mjs errors-loop                      the errors loop, until Stop: PR Watch's new error records triaged
//   node cli.mjs groom-week                       the weekly groom session, when a week went by (the feature runner)
//   node cli.mjs ship <sha> <answer file>         the parse check, a fix session, push, release: shipped, parked or
//                                                 stopping
//   node cli.mjs park <sha|-> <why> <title> <answer file>   the item under Waiting for the maintainer: parked or not
//                                                 parked ('' title: the one <sha>'s subject names)
//   node cli.mjs push <sha> <answer file>         push and release, under the ship lock: pushed or not pushed
//   node cli.mjs replay <folder> <sha> <onto> <from> <answer file>   <from>..<sha> onto <onto>, checked out in that
//                                                 folder: its new sha, or failed
//   node cli.mjs fix-tree <sha> <answer file>     the fix folder clean at <sha>: ready or failed
//   node cli.mjs build-loop [sha] <end file>      the feature or the bug runner's loop (LANE), until it ends; [sha]: a
//                                                 built commit shipped first while the next item builds on it
//   node cli.mjs tools-loop <end file>            the tools runner's loop, until it ends
//   node cli.mjs save-queue <sha>                 that base pushed when it is one WORK.md-only commit on main
// All but the first read the runner's folders from the environment, as ts passes them; the shipping writes its answer,
// one line, in the file named last (while a session of its runs: that session's answer file; node failing then, the
// bash side does not run it again). A loop's end file says "started" as it begins (node failing after: the bash side
// runs it no more), then how it ended: stopped, done or stopping. A wrong call says how and exits 2.
import { writeFileSync } from 'node:fs'
import { failedLines } from '../../devboard/hooks/reader/failedtests.ts'
import { queueBugs, queueFlakes } from './bugitems.ts'
import { buildLoop } from './buildloop.ts'
import { buildWorld, saveWorld } from './buildworld.mjs'
import { errorsLoop } from './errorsloop.ts'
import { errorsWorld } from './errorsworld.mjs'
import { groomWeek } from './groom.ts'
import { groomWorld } from './groomworld.mjs'
import { hold } from './hold.ts'
import { saveQueue } from './inbox.ts'
import { endLines, session } from './session.ts'
import { sessionWorld } from './sessionworld.mjs'
import { isTestsJobStep, TESTS_JOB_STEPS } from './testsjob.ts'
import { testsJob } from './testsloop.ts'
import { testsWorld } from './testsworld.mjs'
import { toolsLoop } from './toolsloop.ts'
import { toolsWorld } from './toolsworld.mjs'
import { park } from './park.ts'
import { pushAndRelease } from './push.ts'
import { replay } from './rebase.ts'
import { ship } from './ship.ts'
import { shipWorld } from './shipworld.mjs'
import { nap, ready } from './waits.ts'
import { lockWorld } from './lockworld.mjs'
import { waitsWorld } from './waitsworld.mjs'
import { bugWorld, folders, logLines, testsState } from './world.mjs'

const USAGE = ['usage: node cli.mjs tests-state <file> <' + TESTS_JOB_STEPS.join('|') + '> [tag] [detail]',
  '       node cli.mjs queue-bugs <tag> <suite log>', '       node cli.mjs queue-flakes <sha> <suite log>',
  '       node cli.mjs tests-job', '       node cli.mjs session <label> <folder> <end file> <prompt>',
  '       node cli.mjs ready [file]', '       node cli.mjs nap <seconds> [file]',
  '       node cli.mjs hold <lock folder> <pid>', '       node cli.mjs errors-loop', '       node cli.mjs groom-week',
  '       node cli.mjs ship <sha> <answer file>', '       node cli.mjs park <sha|-> <why> <title> <answer file>',
  '       node cli.mjs push <sha> <answer file>', '       node cli.mjs replay <folder> <sha> <onto> <from> <answer file>',
  '       node cli.mjs fix-tree <sha> <answer file>', '       node cli.mjs build-loop [sha] <end file>',
  '       node cli.mjs tools-loop <end file>', '       node cli.mjs save-queue <sha>'
].join('\n')
const RUNNER = ['T', 'S', 'LOG']                    // what a session and the waits need: the tools runner has no more
const IN_REPO = [...RUNNER, 'REPO']                 // what a session in ../pr-watch needs: the errors loop, the groom
const SHIPPING = [...IN_REPO, 'DEV', 'W', 'FIX', 'SHIPPED']   // what the shipping needs

const shipping = (end) => shipWorld(folders(process.env, SHIPPING), end)
const answer = (file, said) => writeFileSync(file, said + '\n')

// A runner's loop: "started" in its end file, then how it ended (stopping too exits 0: ts says only node's failures)
async function loop(end, run) {
  answer(end, 'started')
  answer(end, await run())
}

const args = process.argv.slice(3)
const wrong = () => {
  console.error(USAGE)
  process.exit(2)
}

switch (process.argv[2]) {
  case 'tests-state': {
    const [file, step, tag = '', detail = ''] = args
    if (!file || !step || !isTestsJobStep(step) || args.length > 4) wrong()
    testsState(file, step, tag, detail)
    break
  }
  case 'queue-bugs':
  case 'queue-flakes': {
    const [what, log] = args
    if (!what || !log || args.length > 2) wrong()
    const failed = failedLines(logLines(log))
    if (process.argv[2] === 'queue-bugs') queueBugs(bugWorld(folders()), what, log, failed)
    else queueFlakes(bugWorld(folders()), what, failed)
    break
  }
  case 'tests-job':
    if (args.length) wrong()
    testsJob(testsWorld(folders()))
    break
  case 'session': {
    const [label, folder, end, prompt] = args
    if (!label || !folder || !end || prompt === undefined || args.length > 4) wrong()
    writeFileSync(end, endLines(await session(sessionWorld(folders(process.env, RUNNER), folder, end), prompt, label)))
    break
  }
  case 'ready': {                                   // returns at once when the file came: the caller looks at it
    if (args.length > 1) wrong()
    const f = folders(process.env, RUNNER)
    ready(waitsWorld(f), args[0] ?? '', f.held)
    break
  }
  case 'nap': {
    const [seconds, file = ''] = args
    if (!/^\d+$/.test(seconds ?? '') || args.length > 2) wrong()
    nap(waitsWorld(folders(process.env, RUNNER)), Number(seconds), file)
    break
  }
  case 'hold': {
    const [lock, pid] = args
    if (!lock || !pid || args.length > 2) wrong()
    hold(lockWorld(folders(process.env, RUNNER)), lock, pid)
    break
  }
  case 'errors-loop':
    if (args.length) wrong()
    await errorsLoop(errorsWorld(folders(process.env, IN_REPO)))
    break
  case 'groom-week':
    if (args.length) wrong()
    await groomWeek(groomWorld(folders(process.env, IN_REPO)))
    break
  case 'ship': {
    const [sha, end] = args
    if (!sha || !end || args.length > 2) wrong()
    answer(end, await ship(shipping(end), sha))
    break
  }
  case 'park': {
    const [sha, why, title, end] = args
    if (!sha || !why || title === undefined || !end || args.length > 4) wrong()
    answer(end, park(shipping(end), sha, why, title) ? 'parked' : 'not parked')
    break
  }
  case 'push': {
    const [sha, end] = args
    if (!sha || !end || args.length > 2) wrong()
    answer(end, (await pushAndRelease(shipping(end), sha)) ? 'pushed' : 'not pushed')
    break
  }
  case 'replay': {
    const [dir, sha, onto, from, end] = args
    if (!dir || !sha || !onto || !from || !end || args.length > 5) wrong()
    answer(end, (await replay(shipping(end), dir, sha, onto, from)) || 'failed')
    break
  }
  case 'fix-tree': {
    const [sha, end] = args
    if (!sha || !end || args.length > 2) wrong()
    answer(end, shipping(end).fixTree(sha) ? 'ready' : 'failed')
    break
  }
  case 'build-loop': {
    const [first, end] = args.length === 2 ? args : ['', args[0]]
    if (!end || args.length > 2) wrong()
    await loop(end, () => buildLoop(buildWorld(folders(process.env, [...SHIPPING, 'STOP'])), first))
    break
  }
  case 'tools-loop': {
    const [end] = args
    if (!end || args.length > 1) wrong()
    await loop(end, () => toolsLoop(toolsWorld(folders(process.env, [...RUNNER, 'STOP']))))
    break
  }
  case 'save-queue': {
    const [sha] = args
    if (!sha || args.length > 1) wrong()
    saveQueue(saveWorld(folders(process.env, IN_REPO)), sha)
    break
  }
  default:
    wrong()
}
