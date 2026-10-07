// The runner's parts in TypeScript, by node: the files they read and write (world.mjs), then the part itself
// (runner/ts/*.ts, pure). run-queue.sh calls it through ts (runner/ts.sh):
//   node cli.mjs tests-state <file> <state> [tag] [detail]   tests-job.json after that step of the tests job
//   node cli.mjs queue-bugs <tag> <suite log>     each test that fails alone too: a bug item (at most 8)
//   node cli.mjs queue-flakes <sha> <suite log>   each test that passed alone: flaky.log, a bug item
//   node cli.mjs tests-job                        the tests job, until Stop: the full suite on each new release tag
// The last three read the runner's folders from the environment, as ts passes them. A wrong call says how and exits 2.
import { failedLines } from '../../devboard/hooks/reader/failedtests.ts'
import { queueBugs, queueFlakes } from './bugitems.ts'
import { isTestsJobStep, TESTS_JOB_STEPS } from './testsjob.ts'
import { testsJob } from './testsloop.ts'
import { testsWorld } from './testsworld.mjs'
import { bugWorld, folders, logLines, testsState } from './world.mjs'

const USAGE = ['usage: node cli.mjs tests-state <file> <' + TESTS_JOB_STEPS.join('|') + '> [tag] [detail]',
  '       node cli.mjs queue-bugs <tag> <suite log>', '       node cli.mjs queue-flakes <sha> <suite log>',
  '       node cli.mjs tests-job'].join('\n')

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
  default:
    wrong()
}
