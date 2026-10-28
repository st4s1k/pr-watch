// One doctor session for one trouble of one lane (the maintainer, 2026-10-08: "fixing is your responsibility, or
// rather orchestrators responisiblity, the main runner"): at most 3 in 12 h per lane, no usage gate (only the
// account's limit: then again once it resets, at most 30 min later, no try; nor on a login failure: the lanes wait
// for the login, login.ts, then it is again, no try). Its task names what went wrong, the
// log's end and what it may do; it fixes the cause where it lies (PR Watch's scripts as an S · bug item, the tools as
// a tools item in dev/queue/tools/). Each step one queue.log line: "watchdog: <lane> <what went wrong>: <what the doctor did>".
// Pure: the world comes in as a DoctorWorld (watchdog.ts's).
import { MOST, recentTries, triesIn } from '../../devboard/hooks/reader/tries.ts'
import { LIMIT_WAIT, NO_RESET } from './limitwait.ts'
import type { SessionEnd } from './session.ts'
import type { Kind } from '../../devboard/hooks/reader/lanestate.ts'
import type { Lane } from '../../devboard/hooks/reader/watchlanes.ts'

export type DoctorWorld = {
  t: string                                         // the tools root
  log: string                                       // state/queue.log
  laneMark(key: string, kind: Kind): string         // that lane's mark (state/lane-<lane>.json), '' when none
  setLaneMark(key: string, kind: Kind, text: string): void
  say(line: string): void                           // a queue.log line
  lines(): string[]                                 // queue.log's lines
  seconds(): number                                 // the time now, in seconds since 1970
  nap(seconds: number): void                        // sleeps; Stop ends it early
  stopped(): boolean                                // state/STOPPED: the dev board's Stop
  session(task: string, label: string): Promise<SessionEnd>   // one Claude session in ../pr-watch
}

// How a doctor ended: done (its words), again (the usage limit or the login stopped it), left (for the maintainer), stopped (Stop)
export type Cure = { how: 'done'; words: string; sha: string } | { how: 'again' | 'left' | 'stopped' }

// One more try for the lane: false (said, left for the maintainer) when it had 3 in the last 12 h
export function oneMore(w: DoctorWorld, lane: Lane, what: string): boolean {
  const now = w.seconds()
  const tries = w.laneMark(lane.key, 'tries')
  if (recentTries(tries, now) >= MOST) {
    w.say(`watchdog: ${lane.name} ${what}: left for the maintainer (the ${MOST + 1}th in 12 h)`)
    return false
  }
  w.setLaneMark(lane.key, 'tries', `${tries}${now}\n`)
  return true
}

// The try a doctor that could not do its work gives back
function giveBack(w: DoctorWorld, lane: Lane) {
  const kept = triesIn(w.laneMark(lane.key, 'tries'))
  w.setLaneMark(lane.key, 'tries', kept.slice(0, -1).map((t) => `${t}\n`).join(''))
}

// The doctor's task: what went wrong (<said>), the log's last 40 lines, what it may do and its one last line
export const doctorPrompt = (t: string, log: string, said: string, tail: string[]) => `Trouble in pr-watch's ` +
  `development flow: ${said}. The log (${log}), its last 40 lines:\n${tail.join('\n')}\n\nYou are a fresh pr-watch ` +
  "session started by the runners' watchdog. Nobody is watching: the maintainer wants the flow to go on by itself " +
  '("I want to be out of the loop if possible"; charter.md above). Read ' +
  `${t}/README.md, ${t}/run-queue.sh (its commands run in node: ${t}/runner/ts/) and WORK.md's Rules for building, ` +
  'then find why and settle it the way the maintainer would. You may: end a hung process (kill <pid>); rebase a ' +
  "built commit onto main in ../pr-watch-work/fix (keep both sides' intent; where both changed the same words for the " +
  "same reason keep main's; CHANGELOG.md: the item's '### ' section under '## Unreleased'); run tests only in " +
  '../pr-watch-work/fix (TEST_JOBS=4, foreground; ../pr-watch-work/test belongs to the tests job, which tests each ' +
  "release by itself); fix the item's code or a test in ../pr-watch-work/fix and amend; ship a commit whose scripts " +
  `parse with '${t}/run-queue.sh push <sha>' (the tests job tests its release); take an item out of the queue with ` +
  `'${t}/run-queue.sh park <sha or -> <why> [title]' when it cannot be settled tonight. A test that fails in the ` +
  'suite but passes 3 of 3 alone is a flake: it does not block, name it. Fix the cause where it lies, so it fixes ' +
  "itself next time: a fault in PR Watch's scripts as an S · bug item for the bug runner (its text in " +
  `${t}/sessions/doctor-<name>.item: its bold title, then *(S · bug)*, then what went wrong; then run ` +
  `${t}/run-queue.sh queue-add --force doctor-<name> ${t}/sessions/doctor-<name>.item); a fault in the tools (the ` +
  `runners, the watchdog, the dev board) as a tools item the same way, with --lane tools (${t}/run-queue.sh queue-add ` +
  `--force --lane tools doctor-<name> ${t}/sessions/doctor-<name>.item: its bold title first, then *(S · bug)*, then ` +
  'what went wrong; it lands in the tools\' queue folder at its place by the rule; never edit WORK.md yourself). Never edit the ' +
  "tools' scripts yourself, never push to main any other way, never force-push, never touch the installed app, " +
  'its LaunchAgent, ' +
  "real GitHub (beyond main through the runner) or ../pr-watch-work/dev; do not start a runner or a loop (the watchdog " +
  'does). Never end your reply while something of yours runs. End with exactly one last line: READY <full sha of a ' +
  'built item, rebased onto main, to ship first> doctor · <what you did>, or READY - doctor · <what you did>, or ' +
  'FAILED doctor · <why, for the maintainer>.'

// The doctor's words after "doctor · " in its result line
const wordsOf = (result: string) => (result.includes(' · ') ? result.slice(result.indexOf(' · ') + 3) : result)

// One doctor for <lane>'s <what> (<said>: the task's first words); its try counted unless the usage limit stopped it
export async function doctor(w: DoctorWorld, lane: Lane, what: string, said: string): Promise<Cure> {
  if (!oneMore(w, lane, what)) return { how: 'left' }
  w.say(`watchdog: ${lane.name} ${what}: a doctor session is on it`)
  const end = await w.session(doctorPrompt(w.t, w.log, said, w.lines().slice(-40)), 'doctor')
  if (w.stopped()) return { how: 'stopped' }        // stopped meanwhile: nothing starts again
  if (end.result.startsWith('READY')) {
    const sha = end.result.split(' ')[1] ?? '-'
    return { how: 'done', words: wordsOf(end.result), sha: sha === '-' ? '' : sha }
  }
  if (end.limited) {                                // the account's limit: not a try, again once it resets, at most
    // 30 min later: the watchdog looks at no lane while it naps
    const wait = end.limitWait.seconds <= LIMIT_WAIT ? end.limitWait : NO_RESET
    w.say(`watchdog: ${lane.name} ${what}: the usage limit stopped the doctor: ${wait.again}`)
    giveBack(w, lane)
    w.nap(wait.seconds)
    return { how: 'again' }
  }
  if (end.login) {                                  // the login is gone: the next doctor waits for it (waits.ts)
    w.say(`watchdog: ${lane.name} ${what}: the login failed in the doctor: again once it works`)
    giveBack(w, lane)
    return { how: 'again' }
  }
  w.say(`watchdog: ${lane.name} ${what}: left for the maintainer (${end.result || 'no result line'})`)
  return { how: 'left' }
}
