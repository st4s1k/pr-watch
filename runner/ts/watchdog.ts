// The watchdog (it was run-queue.sh's watch and tools_watch; tmux pr-watch-watchdog): a stop of the feature runner that
// is not the maintainer's (STOP) or the end (an empty queue) gets one doctor session, at most 3 in 12 h, then the
// runner starts again; a doctor is no build: no usage gate, only the account's limit; what stopped before the watchdog
// started is settled by whoever started it (2026-10-04, the maintainer: "I want to be sure that work is done, and
// problems are resolved, problems like these, when I clear the session and go to sleep"). The tools runner gone with
// no word of its own starts again (at most 3 times in 12 h). After the dev board's Stop nothing starts again. Pure:
// the runner's world comes in as a WatchWorld, the real one from commands.mjs (watchworld.mjs).
import { QUEUE, TOOLS, type ControlWorld } from './control.ts'
import type { SessionEnd } from './session.ts'

export const LOOK = 60                              // seconds between two looks
export const LIMIT_WAIT = 1800                      // before the doctor again after the account's usage limit
export const MOST = 3                               // doctor sessions (tools runner starts) in 12 h
const HOURS_12 = 43200

export type WatchWorld = ControlWorld & {
  stopped(): boolean                                // state/STOPPED: the dev board's Stop
  lines(): string[]                                 // queue.log's lines
  seconds(): number                                 // the time now, in seconds since 1970
  nap(seconds: number): void                        // sleeps; Stop ends it early
  session(task: string, label: string): Promise<SessionEnd>   // one Claude session in ../pr-watch
  runQueue(args: string[]): void                    // run-queue.sh <args> (start, start-tools), on the newest files
}

// A line of the runner's stop (its time, then 17 characters in, its words)
const STOP_LINE = /^[0-9-]{10} [0-9:]{5} ([^ ].*)?(stopping|stopped \(STOP|the queue is empty)/
// not the runner's own: the watchdog's words, an error record's, a groomed title or the tools runner's (toolsWatch's)
const NOT_ITS = /^[0-9-]{10} [0-9:]{5} ((watchdog|errors|groom): |\[tools\] |(\[bugs\] )? +groomed)/
const TOOLS_LINE = /^[0-9-]{10} [0-9:]{5} \[tools\] /
const ITS_OWN = /^(stopped \(STOP-tools|stopping|no progress on)/   // the tools runner stopped with a reason

// The runner's last stop line in queue.log: its number (from 1) and the line; null when none
export function lastStop(lines: string[]): { n: number; line: string } | null {
  for (let i = lines.length - 1; i >= 0; i--) {
    const line = lines[i]!
    if (STOP_LINE.test(line) && !NOT_ITS.test(line)) return { n: i + 1, line }
  }
  return null
}

const triesIn = (text: string) => text.split(/\s+/).filter((t) => /^\d+$/.test(t)).map(Number)
const recent = (tries: number[], now: number) => tries.filter((t) => t > now - HOURS_12).length

// The doctor's task: the runner's last word and the log's last 40 lines
export const doctorPrompt = (t: string, log: string, line: string, tail: string[]) => 'The pr-watch queue runner ' +
  `stopped. Its last word in ${log}: "${line}". The log's last 40 lines:\n${tail.join('\n')}\n\nYou are a fresh ` +
  "pr-watch session started by the runner's watchdog. Nobody is watching: the maintainer sleeps and wants the queue " +
  'to go on by morning ("I want to be sure that work is done, and problems are resolved"). Read ' +
  `${t}/README.md, ${t}/run-queue.sh (its commands run in node: ${t}/runner/ts/) and WORK.md's Rules for building, ` +
  'then find why it stopped and settle it the way the maintainer would. You may: rebase a built commit onto main in ' +
  "../pr-watch-fix (keep both sides' intent; where both changed the same words for the same reason keep main's; " +
  "CHANGELOG.md: the item's '### ' section under '## Unreleased'); run tests only in ../pr-watch-fix (TEST_JOBS=4, " +
  'foreground; ../pr-watch-test belongs to the tests job, which runs the full suite on each release by itself); fix ' +
  "the item's code or a test in ../pr-watch-fix and amend; ship a commit whose scripts parse with " +
  `'${t}/run-queue.sh push <sha>' (the tests job tests its release); take an item out of the queue with ` +
  `'${t}/run-queue.sh park <sha or -> <why> [title]' when it cannot be settled tonight. A test that fails in the ` +
  'suite but passes 3 of 3 alone is a flake: it does not block, name it. Never push to main any other way, never ' +
  'force-push, never touch the installed app, its LaunchAgent, real GitHub (beyond main through the runner) or ' +
  '../pr-watch-dev; do not start the runner (the watchdog does); do not edit the tools\' scripts (say what should ' +
  'change). Never end your reply while something of yours runs. End with exactly one last line: READY <full sha of ' +
  'a built item, rebased onto main, to test and ship first> doctor · <what you did>, or READY - doctor · <what you ' +
  'did> (the queue goes on from main), or FAILED doctor · <why, for the maintainer>.'

// The tools runner gone with no stop of its own: started again, as the runner is after its doctor. One that stopped
// with a reason ("stopping: …") or by STOP-tools is left as it is (the board shows it), and every one after the dev
// board's Stop; a restart starts it again itself
export function toolsWatch(w: WatchWorld) {
  if (w.has(TOOLS) || w.stopped() || w.named('.restart-').length) return
  const line = w.lines().filter((l) => TOOLS_LINE.test(l)).at(-1) ?? ''
  if (!line || line === w.read('.watchdog-tools-seen').replace(/\n+$/, '')) return   // never started, or seen
  w.write('.watchdog-tools-seen', line + '\n')
  const said = line.slice(25)                       // after "[tools] "
  if (ITS_OWN.test(said)) return
  const now = w.seconds()
  if (recent(triesIn(w.read('.watchdog-tools-tries')), now) >= MOST) {
    return w.say('watchdog: the tools runner stopped a 4th time in 12 h: left for the maintainer')
  }
  w.append('.watchdog-tools-tries', String(now))
  w.say(`watchdog: the tools runner stopped with no word of its own (last: ${said}): starting it again`)
  w.runQueue(['start-tools'])
}

// One stop of the runner settled by a doctor: 'again' when the doctor waits for the usage limit, 'ended' when the
// runner started again, else the watchdog's own end ('done': its exit status 0; 'left': 1, for the maintainer)
async function doctor(w: WatchWorld, n: number, line: string): Promise<'again' | 'ended' | 'done' | 'left'> {
  const tries = triesIn(w.read('.watchdog-tries'))
  const now = w.seconds()
  if (recent(tries, now) >= MOST) {
    w.say('watchdog: 3 doctor sessions in 12 h: left for the maintainer')
    return 'left'
  }
  w.append('.watchdog-tries', String(now))
  w.say(`watchdog: the runner stopped (${line.slice(17)}): a doctor session settles it`)
  const end = await w.session(doctorPrompt(w.t, w.log, line, w.lines().slice(-40)), 'doctor')
  if (w.stopped()) return 'done'                    // stopped meanwhile: the runner stays stopped
  const sha = end.result.split(' ')[1] ?? ''
  if (end.result.startsWith('READY')) {
    const first = sha === '-' ? '' : sha
    w.say(`watchdog: starting the runner again${first ? `, ${first.slice(0, 7)} first` : ''}`)
    w.runQueue(first ? ['start', first] : ['start'])
    return 'ended'
  }
  if (end.limited) {                                // the account's limit: not a try, again in 30 min
    w.say('watchdog: the usage limit stopped the doctor: again in 30 min')
    w.write('.watchdog-seen', `${n - 1}\n`)
    w.write('.watchdog-tries', tries.map((t) => `${t}\n`).join(''))
    w.nap(LIMIT_WAIT)
    return 'again'
  }
  w.say(`watchdog: left for the maintainer: ${end.result || 'no result line'}`)
  return 'left'
}

// run-queue.sh watch: until the maintainer's stop, the end, or a stop left for the maintainer; its exit status
export async function watch(w: WatchWorld): Promise<number> {
  w.touch('.watchdog-tries')
  w.write('.watchdog-seen', `${lastStop(w.lines())?.n ?? ''}\n`)
  for (;;) {
    w.sleep(LOOK)
    if (w.stopped()) return 0                       // the dev board's Stop: nothing is started again
    toolsWatch(w)
    if (w.has(QUEUE) || w.running('run-queue.sh (push|ship|fix|park)')) continue   // it runs, or a step by hand
    const last = lastStop(w.lines())
    if (!last || last.n <= (Number(w.read('.watchdog-seen').trim()) || 0)) continue
    w.write('.watchdog-seen', `${last.n}\n`)
    if (/stopped \(STOP|the queue is empty/.test(last.line)) return 0   // the maintainer's, or done: the Mac may sleep
    const how = await doctor(w, last.n, last.line)
    if (how === 'done') return 0
    if (how === 'left') return 1
  }
}
