// The runner's parts one by one, by node (node runner/ts/cli.mjs <part> <args>): for a hand run and the tests; the
// runner itself runs them inside its commands (commands.mjs). Each: its arguments as its usage says them (<needed>,
// [not needed]); help says what it does (run-queue.sh help prints it); run gives its exit status (none: 0).
import { writeFileSync } from 'node:fs'
import { failedLines } from '../../devboard/hooks/reader/failedtests.ts'
import { queueFlakes } from './bugitems.ts'
import { flakyTests } from './cargoworld.mjs'
import { hold } from './hold.ts'
import { lockWorld } from './lockworld.mjs'
import { tellSession } from './flowworld.mjs'
import { runSession } from './sessionworld.mjs'
import { isTestsJobStep, TESTS_JOB_STEPS } from './testsjob.ts'
import { replay } from './rebase.ts'
import { shipWorld } from './shipworld.mjs'
import { nap, ready } from './waits.ts'
import { waitsWorld } from './waitsworld.mjs'
import { lookOnce } from './watchdog.ts'
import { watchWorld } from './watchworld.mjs'
import { bugWorld, fillPrompt, folders, logLines, testsState } from './world.mjs'

const f = folders()

// A value its usage names that is not one of them: said how, exit status 2
const wrong = (usage) => {
  console.error(`usage: node cli.mjs ${usage}`)
  return 2
}

const FIX_SESSION = 'fix-session <end file> <first|retry> <over file> <answer file|-> <prompt>'
const STEPS = `tests-state <file> <${TESTS_JOB_STEPS.join('|')}> [tag] [detail]`

export const PARTS = {
  'tests-state': { args: '<file> <step> [tag] [detail]',
    help: 'the tests job moves on: <file> (state/tests-job.json) after that step, for the board\'s Tests job card.',
    run: ([file, step, tag = '', detail = '']) => {
      if (!isTestsJobStep(step)) return wrong(STEPS)
      testsState(file, step, tag, detail)
    } },
  'queue-flakes': { args: '<sha> <suite log>',
    help: 'each test that passed in the rerun: a line in state/flaky.log and an item for the tests runner, unless one is queued already.',
    run: ([sha, log]) => {
      queueFlakes(bugWorld(f), sha, failedLines(logLines(log)))
    } },
  ready: { args: '[file]',
    help: 'returns once a Claude session may start (no pause, no stop, health green), or that file came.',
    run: ([file = '']) => {
      ready(waitsWorld(f), file, f.held)
    } },
  nap: { args: '<seconds> [file]',
    help: 'sleeps that many seconds; that file ends it early.',
    run: ([seconds, file = '']) => {
      if (!/^\d+$/.test(seconds)) return wrong('nap <seconds> [file]')
      nap(waitsWorld(f), Number(seconds), file)
    } },
  hold: { args: '<lock folder> <pid> [what]',
    help: 'returns once that lock is held for that pid.',
    run: ([lock, pid, what = 'step by hand']) => {
      hold(lockWorld(f), lock, pid, { who: f.who, what, next: `takes its ${what}` })
    } },
  replay: { args: '<folder> <sha> <onto> <from>',
    help: '<from>..<sha> replayed onto <onto>, checked out in that folder: prints the new sha, or failed (exit 1).',
    run: async ([dir, sha, onto, from]) => {
      const moved = await replay(shipWorld(f), dir, sha, onto, from)
      console.log(moved || 'failed')
      return moved ? 0 : 1
    } },
  // the ship is Rust's (board-window/src/ship/ship.rs), and so is the session it starts here (prw-dev run session)
  'fix-session': { args: '<end file> <first|retry> <over file> <answer file|-> <prompt>',
    help: "one fix session of a ship in the clone (retry: on Opus, high); its end is written to the end file as JSON.\nThe over file, once there, ends its wait to start; a session that started writes its answer file's path to the answer file.",
    run: async ([end, which, over, answer, prompt]) => {
      if (which !== 'first' && which !== 'retry') return wrong(FIX_SESSION)
      const ended = await runSession(f, f.repo, fillPrompt(prompt, f), 'fix', { retry: which === 'retry', overFile: over },
        answer === '-' ? '' : answer)
      writeFileSync(end, JSON.stringify(ended))
    } },
  'flaky-tests': { args: '<sha> <test>...',
    help: 'each test that failed in a ship\'s cargo check and passed alone ("<binary> <test>"): a line in state/flaky.log and an item for the tests runner.',
    run: ([sha, ...tests]) => {
      flakyTests(f, sha, tests)
    } },
  'fix-tree': { args: '<sha>',
    help: 'the fix folder clean at <sha>: exit 0, else 1.',
    run: ([sha]) => (shipWorld(f).fixTree(sha) ? 0 : 1) },
  // a Rust session's word to another session (board-window/src/session/world.rs): the sending is node's until its slice
  tell: { args: '<name> <text>',
    help: 'one message sent to the live Claude session of that name (the dev chat: pr-watch-dev).',
    run: ([name, text]) => {
      tellSession(name, text, f.s)
    } },
  'watch-look': { args: '',
    help: 'the watchdog looks at every lane once (a doctor session when it finds trouble).',
    run: async () => {
      await lookOnce(watchWorld(f))
    } },
}
