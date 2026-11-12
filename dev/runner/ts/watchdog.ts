// The watchdog (tmux pr-watch-watchdog): every lane (the three runners, the tests job, the errors loop, the health
// loop) and every kind of trouble gets a doctor session (doctor.ts; at most 3 in 12 h per lane, no usage gate): a
// stop that is not the maintainer's (STOP); a release that failed, fixed and cut again; a stage or
// session stuck (devboard/hooks/reader/lanehang.ts), its hung process ended by the doctor, else the lane restarted (a
// build being shipped ships first: nothing is lost). A lane gone with no word of its own starts again. The
// maintainer, 2026-10-08: "I want to be out of the loop if possible ... fixing is your responsibility, or rather
// orchestrators responisiblity, the main runner", then "too narrow of a rule" on one that only unstuck runners. It
// starts again by itself on new files (its code changed), so a change to it is live at once. After the dev board's
// Stop nothing starts again; a runner or the tests job paused by you gets no doctor until Resume.
// It also reads PR Watch's moves through prw every 10 min and tells pr-watch-dev what flowed wrong (flowlook.ts),
// and starts the three systems' daily run once a day (board-window/src/cmds/systemsday.rs).
// Pure: the runner's world comes in as a WatchWorld, the real one from commands.mjs (watchworld.mjs).
import { hm } from '../../devboard/hooks/reader/clock.ts'
import { awake, hoursMinutes, usually } from '../../devboard/hooks/reader/hang.ts'
import { ALL, OFF_WHY } from '../../devboard/hooks/reader/holds.ts'
import { idOf, laneBy } from '../../devboard/hooks/reader/lanetable.ts'
import { labels, under, type Proc } from '../../devboard/hooks/reader/procs.ts'
import { noted, notes, noteText, SLEEP_FILE } from '../../devboard/hooks/reader/sleep.ts'
import { buildersOf, REFACTOR2 } from './builders.ts'
import { holdsOf, keyOf, RUNNERS, setHold, startLoop, startRunner, TESTS, type ControlWorld } from './control.ts'
import { DARK_FILE, darkNext, darkOf, darkText } from './darkwake.ts'
import { doctor, oneMore, type Cure, type DoctorWorld } from './doctor.ts'
import { ended, lifeOf, lookOf, said, stopIn, stuckIn, type Look } from '../../devboard/hooks/reader/lanehang.ts'
import { HAND, laneLines, LANES, leftToYou, type Lane } from '../../devboard/hooks/reader/watchlanes.ts'
import { flowLook, type FlowWorld } from './flowlook.ts'
import { docsLook, type DocsLookWorld } from './docsweep.ts'
import { groomLook, type GroomLookWorld } from './groomtick.ts'
import { waitsIn, type MacRead } from './macwait.ts'
import { cutDue, type ReleaseWorld } from './release.ts'
import { procsOf, releaseIn } from './trouble.ts'

export const LOOK = 60                              // seconds between two looks
const SEEN_STUCK = '.watchdog-stuck'                // the stuck stages a doctor had: "<lane> <stage> <id>", a line each
const ALWAYS = [TESTS]                              // loops that start again whenever their session is gone, seen
// running before or not (2026-10-15: the tests job ended at 03:08 and nothing started it again)
const CLAUDE_QUIET = '.watchdog-claude-quiet'        // the stuck one it said "Claude is not answering" for: "<lane> <stage> <id>"
const NOT_STUCK = 'not stuck'                       // what a doctor says of a build that runs fine
const CUT_TRIED = '.watchdog-cut'                  // when it last started a cut: not again within the hour
const LOGIN_FAILED = 'login-failed'                 // state/login-failed: a session ended on the login (login.ts)
const UP = '.watchdog-up'                           // the lanes' tmux sessions it saw running at its last look
export const CUT = 'pr-watch-release-again'          // the tmux session that cuts a release again: the watchdog never
// waits for the ship lock
export const SYSTEMS = 'pr-watch-systems'            // the tmux session of the three systems' daily run (cmds/systemsday.rs)
const SYSTEMS_TRIED = '.watchdog-systems'           // when it last started that run: once a day
export const FINDER = 'pr-watch-finder'            // the tmux session of the Refactor lane's finder pass (cmds/refactorfind.rs)
const FINDER_TRIED = '.watchdog-finder'            // when it last started that pass: once a day
const DAY = 24 * 3600                               // seconds between two starts of it

export type WatchWorld = ControlWorld & DoctorWorld & FlowWorld & Pick<GroomLookWorld, 'groomTick'> & Pick<DocsLookWorld, 'sweptAgo'> & Pick<ReleaseWorld, 'seconds' | 'tagAt'> & {
  tagged(version: string): boolean                 // that release is tagged on origin
  targetNet(): void                                 // target-sweep net: idle or, under 30 GB free, any target/ not in use deleted
  unreleased(): boolean                             // main has app changes and an Unreleased section after the newest tag
  table(): Proc[]                                   // every process (ps)
  panes(name: string): string[]                     // the pids of that tmux session's panes
  held(): boolean                                   // no Claude session starts: a Pause, the health check red
  macWaits(): MacRead                              // the ticket sessions that wait for the Mac: the runners hold
  steps(answer: string): string                     // a runner session's steps, as live writes them (<answer>.live)
  mtime(path: string): number | null                // when a file was last written to (ms); null: not there
  asleep(): number | null                           // seconds the Mac's clocks slept since it started; null: not read
  claudeAt(): number | null                         // seconds since 1970 of the newest Claude transcript write; null: not read
  dark(): boolean                                   // the Mac is in dark wake now: no screen, slow (darkwake.ts)
  code(): string                                    // the watchdog's code as one stamp: it changes when a file does
  again(): void                                     // the watchdog started again on the new files, in its own pane
}

// Where to look on in <lines>: just after the saved line, found by its words, so a board change to how the lanes are
// split moves nothing. Nothing saved is 0; a line no longer there, or a count saved by an older watchdog, is a count.
function seen(w: WatchWorld, l: Lane, lines: string[]): number {
  const saved = w.laneMark(l.key, 'seen').replace(/\n$/, '')   // the last of the lane's own lines the watchdog handled
  if (/^\d*$/.test(saved)) return Number(saved) || 0
  const at = lines.lastIndexOf(saved)
  return at < 0 ? lines.length : at + 1
}
// Handled up to <upto> lines: save the last of them (its time and words)
const mark = (w: WatchWorld, l: Lane, lines: string[], upto: number) => w.setLaneMark(l.key, 'seen', `${lines[upto - 1] ?? '0'}\n`)

// The lane started again: a runner (a build first, when one was being shipped), else its loop
function startLane(w: WatchWorld, l: Lane, first = '') {
  if (l.runner) startRunner(w, l.tmux, first)
  else startLoop(w, l.tmux)
}

// The lane ended and started again; a runner the maintainer asked to stop after its item still stops after it
function restartLane(w: WatchWorld, l: Lane, first: string) {
  const id = RUNNERS.find((r) => r.name === l.tmux)?.id
  const kept = id ? holdsOf(w).holds.stopped[id] : undefined
  w.kill(l.tmux)
  startLane(w, l, first)
  if (id && kept) setHold(w, 'stopped', id, kept)
}

// What the doctor did, after its words: the lane started again, a release cut again, the lane restarted
const after = (cure: Cure, then: string) => (cure.how === 'done' ? `${cure.words}${then ? `; ${then}` : ''}` : '')

// A release that failed: one doctor, then cut again
async function release(w: WatchWorld, l: Lane, k: Look): Promise<boolean> {
  const r = releaseIn(k.lines, seen(w, l, k.lines))
  if (!r) return false
  mark(w, l, k.lines, r.n + 1)
  const what = `release ${r.version} failed`
  if (w.tagged(r.version)) {                        // cut since (a later push or the watchdog's cut): no doctor, no cut
    w.say(`watchdog: ${l.name} ${what}, since released`)
    return true
  }
  const cure = await doctor(w, l, what, `${l.name}'s release ${r.version} failed ("${said(r.line).trim()}"). Find why ` +
    'and fix its cause; the watchdog cuts it again after you (run-queue.sh release), so do not cut it yourself')
  if (cure.how === 'again') mark(w, l, k.lines, r.n)
  if (cure.how !== 'done') return true
  const busy = w.has(CUT)
  const lane = l.tmux === REFACTOR2 ? 'refactor BUILDER=2' : laneBy('session', l.key)?.env ?? ''   // LANE= of that runner; '' for the feature runner, a job or a loop
  const sha = cure.how === 'done' ? cure.sha : ''
  // the doctor's own commit is pushed first (push releases it), never cut without it
  if (!busy) w.start(CUT, `LANE=${lane} ${w.t}/run-queue.sh ${sha ? `push ${sha}` : 'release'}`)   // its line in its lane's
  w.say(`watchdog: ${l.name} ${what}: ${after(cure, busy ? 'a cut runs already' : sha ? `the doctor's ${sha.slice(0, 7)} pushed, cut again` : 'cut again')}`)
  return true
}

// The cut of what pushes left unreleased, when it is due (release.ts cutDue): run-queue.sh release in its own session
function cutLeft(w: WatchWorld) {
  const now = w.seconds()
  if (w.has(CUT) || !cutDue(now, w.tagAt(), w.unreleased())) return
  if (now - (Number(w.read(CUT_TRIED)) || 0) < 3600) return   // a cut that released nothing is not tried every minute
  w.write(CUT_TRIED, `${now}\n`)
  w.start(CUT, `LANE= ${w.t}/run-queue.sh release`)
  w.say('watchdog: unreleased commits on main: release cut')
}

// The three systems' daily run (cmds/systemsday.rs), when a day went by since it was started: run-queue.sh systems-day in a
// session of its own, with the Refactor lane's tag in queue.log. The copy's run takes up to an hour when a machine is off,
// and the watchdog never waits for it, as for a cut
function systemsDue(w: WatchWorld) {
  const now = w.seconds()
  if (w.has(SYSTEMS) || now - (Number(w.read(SYSTEMS_TRIED)) || 0) < DAY) return
  w.write(SYSTEMS_TRIED, `${now}\n`)
  w.start(SYSTEMS, `LANE=refactor ${w.t}/run-queue.sh systems-day`)
}

// The Refactor lane's finder pass (cmds/refactorfind.rs), once a day: run-queue.sh refactor-find in a session of its own; it does nothing
// while the Refactor queue has an item
function finderDue(w: WatchWorld) {
  const now = w.seconds()
  if (w.has(FINDER) || now - (Number(w.read(FINDER_TRIED)) || 0) < DAY) return
  w.write(FINDER_TRIED, `${now}\n`)
  w.start(FINDER, `LANE=refactor ${w.t}/run-queue.sh refactor-find`)
}

// A runner that stopped with a word of its own: one doctor, then it starts again (not while the login fails: no doctor,
// it starts again and waits for the login, login.ts); one gone with no word starts again
async function down(w: WatchWorld, l: Lane, k: Look, wasUp: boolean): Promise<boolean> {
  const stop = l.runner ? stopIn(k.lines, seen(w, l, k.lines)) : null
  if (stop) {
    mark(w, l, k.lines, stop.n + 1)
    const what = `stopped (${said(stop.line).trim()})`
    if (w.read(LOGIN_FAILED)) {                     // a session ended on the login: nothing a doctor can fix
      startLane(w, l)
      w.say(`watchdog: ${l.name} ${what}: the login fails, no doctor; started again, it waits for the login`)
      return true
    }
    const cure = await doctor(w, l, what, `${l.name} stopped; its last word: "${said(stop.line).trim()}"`)
    if (cure.how === 'again') mark(w, l, k.lines, stop.n)
    if (cure.how !== 'done') return true
    startLane(w, l, cure.sha)
    w.say(`watchdog: ${l.name} ${what}: ${after(cure, `started again${cure.sha ? `, ${cure.sha.slice(0, 7)} first` : ''}`)}`)
    return true
  }
  const last = k.lines.at(-1) ?? ''
  if ((!wasUp && !ALWAYS.includes(l.tmux)) || holdsOf(w).holds.waiting[keyOf(l.tmux)] === OFF_WHY || (l.runner && ended(k.lines))) {
    return false                                    // never seen running, turned off by you, or it said why it ended
  }
  const what = `stopped with no word of its own${last ? ` (last: ${said(last).trim()})` : ''}`
  if (!oneMore(w, l, what)) return true
  startLane(w, l)
  w.say(`watchdog: ${l.name} ${what}: started it again`)
  return true
}

// That hang may get a doctor again: its doctor did not run, or its session went on after it (a later hang is another)
const forget = (w: WatchWorld, key: string) => w.write(SEEN_STUCK, w.read(SEEN_STUCK).replace(`${key}\n`, ''))

// Every Claude session silent as long as the stuck one: Claude's service stalls, not that session (2026-10-19: all sat
// silent 11:19-11:40, and a doctor spent one of three tries). Said once; no doctor until some session moves again.
function claudeSilent(w: WatchWorld, key: string, quiet: Date, what: string) {
  const at = w.claudeAt()
  if (at === null || at > quiet.getTime() / 1000) {
    if (w.read(CLAUDE_QUIET)) w.write(CLAUDE_QUIET, '')
    return false
  }
  if (w.read(CLAUDE_QUIET).trim() !== key) {
    w.write(CLAUDE_QUIET, `${key}\n`)
    w.say(`watchdog: Claude is not answering, waiting (${what})`)
  }
  return true
}

// A stage or session stuck: one doctor, which ends the hung process; still stuck after it, the lane restarts
async function stuck(w: WatchWorld, l: Lane, k: Look, look: () => Look): Promise<boolean> {
  const s = stuckIn(l, k)
  const key = s && `${l.key} ${s.stage} ${s.id}`
  if (!s || !key || w.read(SEEN_STUCK).split('\n').includes(key)) return false
  const named = labels(k.table)                     // the session's own agy (live beside it), not a review it started
  const agy = s.stage === 'Build' || s.stage === 'triage'
    ? k.table.find((p) => k.tree.has(p.pid) && named.has(p.ppid) && /(?:^|\/)agy -p /.test(p.command)) : undefined
  if (agy) {                                        // an Antigravity session: no doctor, the runner goes on as Claude
    w.end(agy.pid)                                  // (session.ts: it ended with no result line)
    w.say(`watchdog: ${l.name} ${s.stage} Antigravity session stuck: ended, it goes on as Claude`)
    return true
  }
  const quiet = lifeOf(s, k)
  if (claudeSilent(w, key, quiet && quiet > s.since ? quiet : s.since, `${l.name} ${s.stage}`)) return false
  w.write(SEEN_STUCK, [...w.read(SEEN_STUCK).split('\n').filter(Boolean).slice(-20), key].join('\n') + '\n')
  const runs = (at: Look) => hoursMinutes(awake(s.since, at.now, at.asleep))   // the Mac's sleep not counted
  const what = `${s.stage} stuck ${runs(k)} (${usually(s.usual)})`
  const cure = await doctor(w, l, what, `${l.name}'s ${s.stage} is stuck: it runs ${runs(k)} awake (${usually(s.usual)}), ` +
    `no new line or step from it since ${hm(quiet && quiet > s.since ? quiet : s.since)}. Its processes (pid · running ` +
    `for · command):\n${procsOf(k).join('\n')}\n${k.lock ? `The ship lock (state/.ship.lock) is held by ${k.lock}.\n` : ''}` +
    `Find the hung one and end it (kill <pid>); still stuck after you, the watchdog restarts ${l.name} (a build ` +
    'being shipped ships first: nothing is lost)')
  if (cure.how === 'again') forget(w, key)
  if (cure.how !== 'done') return true
  const later = look()
  const again = stuckIn(l, later)                   // the same one: still stuck
  const same = !!again && again.stage === s.stage && again.id === s.id
  const healthy = cure.words.includes(NOT_STUCK) && !cure.sha     // its words: not stuck, nothing ended (2026-10-25: a clock change)
  const still = same && !healthy                    // a healthy build is left running; the next look decides
  if (still) restartLane(w, l, cure.sha || s.sha)
  else forget(w, key)
  w.say(`watchdog: ${l.name} ${s.stage} unstuck (it ran ${runs(later)}): ` +
    after(cure, still ? `${l.name} restarted` : ''))
  return true
}

// The Mac's sleep, noted now (state/.mac-sleep, read by the board too), its dark wake counted as sleep
// (state/.mac-dark): its notes, the newest now; the notes as they were when the reading failed
const HELD_FILE = '.watchdog-held'                // in state/: seconds since 1970 of the last look that saw the sessions held

function noteSleep(w: WatchWorld) {
  const old = notes(w.read(SLEEP_FILE))
  const slept = w.asleep()
  if (slept === null) return old
  const dark = darkNext(darkOf(w.read(DARK_FILE)), w.seconds(), slept, w.dark())
  w.write(DARK_FILE, darkText(dark))
  const asleep = noted(old, { at: w.seconds(), slept: slept + dark.dark })
  w.write(SLEEP_FILE, noteText(asleep))
  return asleep
}

// When each process was first seen, in state/.watchdog-pids ("<pid> <seconds>"): a new one is a sign of life (lanehang.ts)
function seePids(w: WatchWorld, table: { pid: string }[]): Record<string, number> {
  const old: Record<string, number> = {}
  for (const l of w.read(PIDS_FILE).split('\n')) { const [pid, at] = l.split(' '); if (pid && at !== undefined) old[pid] = Number(at) }
  const first = Object.keys(old).length === 0       // no earlier look: all are old to us (0), none new
  const now: Record<string, number> = {}
  for (const p of table) now[p.pid] = old[p.pid] ?? (first ? 0 : w.seconds())
  w.write(PIDS_FILE, Object.entries(now).map(([pid, at]) => `${pid} ${at}\n`).join(''))
  return now
}
const PIDS_FILE = '.watchdog-pids'

// What the watchdog sees now: queue.log and each lane's lines, the processes, the waits, the ship lock's holder, the
// Mac's sleep
function seeNow(w: WatchWorld) {
  const log = w.lines()
  const table = w.table()
  const pid = w.read('.ship.lock/pid').trim()
  const holder = table.find((p) => p.pid === pid)?.command.split('\n')[0]!.slice(0, 160) ?? 'a process that is gone'
  const note = w.read('.ship.lock/for').trim()       // who and what for (hold.ts): "the bug runner: release v1.154.3"
  const now = new Date(w.seconds() * 1000)
  const held = w.held()
  if (held) w.write(HELD_FILE, `${w.seconds()}\n`)    // the last look that saw a hold: when it ends, the sessions' quiet time starts
  const heldAt = Number(w.read(HELD_FILE).trim()) || 0
  return { log, own: laneLines(log), table, held, now, pid, heldAt: heldAt ? new Date(heldAt * 1000) : null, firstSeen: seePids(w, table),
    lock: pid ? `${pid} · ${holder}${note ? ` (${note})` : ''}` : '', asleep: noteSleep(w),
    yields: waitsIn(w.macWaits()).length > 0 }   // a hold is no hang (macwait.ts)
}

// A runner paused by you: the header's Pause or its own; the tests job by its own
const pausedByYou = (w: WatchWorld, l: Lane) => {
  const paused = holdsOf(w).holds.paused
  return leftToYou(l, ALL in paused, (lane) => idOf(lane) in paused)
}

// What it sees of one lane (lanehang.ts): its lines, its processes, its sessions' steps, the ship lock
const lookAt = (w: WatchWorld, l: Lane, s = seeNow(w)): Look =>
  lookOf(l, s, (o) => under(s.table, w.panes(o.tmux)), (answer) => w.steps(answer), (path) => w.mtime(path))

// One look at every lane, at most one doctor in it: true when it acted (the next look sees the world after it). The
// lanes it saw running are kept in state/.watchdog-up, so one gone since is seen after its own restart too
export async function lookOnce(w: WatchWorld): Promise<boolean> {
  const seen = seeNow(w)
  const up = new Set(w.read(UP).split('\n').filter(Boolean))
  const keep = (name: string, on: boolean) => {
    if (on) up.add(name)
    else up.delete(name)
    w.write(UP, [...up].map((n) => `${n}\n`).join(''))
  }
  const one = buildersOf(w.read('sessions.json'), 'refactor') === 1
  for (const l of LANES) {
    if (w.stopped()) return false
    if (one && l.tmux === REFACTOR2) continue            // one builder: the second is off, not down
    if (w.there(`.restart-${l.tmux}`)) continue     // a planned restart (run-queue.sh restart) starts it itself
    if (pausedByYou(w, l)) continue                 // its session waits for your Resume: no doctor until then
    const k = lookAt(w, l, seen)
    const running = w.has(l.tmux)
    if (!running && l.runner && w.running(HAND)) continue   // a push, a ship, a fix or a park by hand: after it
    const wasUp = up.has(l.tmux)
    keep(l.tmux, running)
    if (l.runner && l.key !== 'tools' && (await release(w, l, k))) return true
    if (!running && (await down(w, l, k, wasUp))) return true
    if (running && (await stuck(w, l, k, () => lookAt(w, l)))) return true
  }
  return false
}

// run-queue.sh watch: until the dev board's Stop, or until its code changed (it starts again on the new files)
export async function watch(w: WatchWorld): Promise<number> {
  const code = w.code()
  const log = laneLines(w.lines())
  for (const l of LANES) {                          // what went wrong before it first started is settled by whoever
    const mine = log[l.key] ?? []                   // started it; a count saved before is made a line, once
    const saved = w.laneMark(l.key, 'seen')
    if (!saved || /^\d+\n?$/.test(saved)) mark(w, l, mine, saved ? seen(w, l, mine) : mine.length)
  }
  for (;;) {
    w.sleep(LOOK)
    if (w.stopped()) return 0                       // the dev board's Stop: nothing is started again
    if (w.code() !== code) {
      w.say('watchdog: its code changed: it starts again on the new files')
      w.again()
      return 0
    }
    await lookOnce(w)
    try {
      cutLeft(w)
      flowLook(w)                                   // PR Watch's flow, at most once per 10 min (flowlook.ts)
    } catch (e) {
      w.say(`watchdog: cut or flow look failed (${e instanceof Error ? e.message : e})`)   // never the watchdog's end
    }
    try {
      systemsDue(w)                                 // the three systems' daily run, in a session of its own (cmds/systemsday.rs)
      finderDue(w)                                  // the Refactor lane's finder pass, once a day (cmds/refactorfind.rs)
    } catch (e) {
      w.say(`watchdog: systems look failed (${e instanceof Error ? e.message : e})`)
    }
    try {
      groomLook(w)                                  // the queue groom's code check, and its model sweep when due (groomtick.ts)
    } catch (e) {
      w.say(`watchdog: groom look failed (${e instanceof Error ? e.message : e})`)
    }
    try {
      docsLook(w)                                   // the daily docs sweep, in its own tmux session (docsweep.ts)
    } catch (e) {
      w.say(`watchdog: docs look failed (${e instanceof Error ? e.message : e})`)
    }
    try {
      w.targetNet()                                 // the build files' net, at most hourly while the disk has room
    } catch (e) {
      w.say(`watchdog: target net failed (${e instanceof Error ? e.message : e})`)
    }
  }
}
