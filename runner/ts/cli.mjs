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
// All but the first read the runner's folders from the environment, as ts passes them. A wrong call says how and
// exits 2.
import { writeFileSync } from 'node:fs'
import { failedLines } from '../../devboard/hooks/reader/failedtests.ts'
import { queueBugs, queueFlakes } from './bugitems.ts'
import { errorsLoop } from './errorsloop.ts'
import { errorsWorld } from './errorsworld.mjs'
import { groomWeek } from './groom.ts'
import { groomWorld } from './groomworld.mjs'
import { hold } from './hold.ts'
import { endLines, session } from './session.ts'
import { sessionWorld } from './sessionworld.mjs'
import { isTestsJobStep, TESTS_JOB_STEPS } from './testsjob.ts'
import { testsJob } from './testsloop.ts'
import { testsWorld } from './testsworld.mjs'
import { nap, ready } from './waits.ts'
import { lockWorld } from './lockworld.mjs'
import { waitsWorld } from './waitsworld.mjs'
import { bugWorld, folders, logLines, testsState } from './world.mjs'

const USAGE = ['usage: node cli.mjs tests-state <file> <' + TESTS_JOB_STEPS.join('|') + '> [tag] [detail]',
  '       node cli.mjs queue-bugs <tag> <suite log>', '       node cli.mjs queue-flakes <sha> <suite log>',
  '       node cli.mjs tests-job', '       node cli.mjs session <label> <folder> <end file> <prompt>',
  '       node cli.mjs ready [file]', '       node cli.mjs nap <seconds> [file]',
  '       node cli.mjs hold <lock folder> <pid>', '       node cli.mjs errors-loop', '       node cli.mjs groom-week'
].join('\n')
const RUNNER = ['T', 'S', 'LOG']                    // what a session and the waits need: the tools runner has no more
const IN_REPO = [...RUNNER, 'REPO']                 // what a session in ../pr-watch needs: the errors loop, the groom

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
  case 'ready': {                                   // the bash side looks at the file itself (common.sh ready)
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
  default:
    wrong()
}
