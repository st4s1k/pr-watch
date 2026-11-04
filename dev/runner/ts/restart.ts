// The runners' restart on new files (it was run-queue.sh's restart and restart_wait; the tools runner asks for it after
// it merged runner files): each runner that runs stops after its item and starts again as soon as its session ended;
// the board says "restarts after this item", never "stopping" or "stopped". One that does not run stays as it is, and
// one you stopped after its item stays stopped.
// Pure: the runner's world comes in as a ControlWorld, the real one from commands.mjs (controlworld.mjs).
import { isoSeconds } from '../../devboard/hooks/reader/clock.ts'
import { OFF_WHY, STOPPED, WATCHDOG_KEY } from '../../devboard/hooks/reader/holds.ts'
import { ERRORS, HEALTH, heldOf, holdsOf, MARK, RESTART, RUNNERS, setHold, startLoop, startRunner, startWatchdog, TESTS, WATCHDOG,
  type ControlWorld } from './control.ts'

export const RESTART_WHY = 'a restart on new code'   // the stop a restart puts on a runner (held() says: by a rule)

export const LOOK = 3                               // seconds between two looks at the runners that end

// The watchdog on the new files at once, unless its doctor works now (it starts again by itself once it sees its
// code changed) or you turned it off (run-queue.sh unwatch)
function watchdogAgain(w: ControlWorld) {
  if (holdsOf(w).holds.waiting[WATCHDOG_KEY] === OFF_WHY) return
  if (!w.running(`${w.t}/runner/ts/cli.mjs live [^ ]*-doctor.txt doctor`)) w.kill(WATCHDOG)
  startWatchdog(w)
}

// The tests job on the new files too, if it is gone (2026-10-15: v1.172.9 and v1.172.10 had no full test run, the job
// had ended at 03:08 and no restart named it); one you turned off (stop-tests) stays off
function testsAgain(w: ControlWorld) {
  if (holdsOf(w).holds.waiting.suite !== OFF_WHY) startLoop(w, TESTS)
}

// The errors loop on the new files too (2026-11-03: it ran code from 26 Oct): a triage session that runs ends with it,
// its batch comes again (the loop gives it back at its start); one you turned off (stop-errors) stays off
function errorsAgain(w: ControlWorld) {
  if (!w.has(ERRORS)) return
  w.kill(ERRORS)
  startLoop(w, ERRORS)
}

// The health loop on the new files too (2026-11-03: it ran code from 26 Oct, so its log cleanup never ran): the pass that
// runs ends with it; one that is gone stays gone
function healthAgain(w: ControlWorld) {
  if (!w.has(HEALTH)) return
  w.kill(HEALTH)
  startLoop(w, HEALTH)
}

// Each of <names> gets its mark and a stop by a rule, and the wait that starts them again runs (see restart below)
export function askRestart(w: ControlWorld, names: string[]) {
  for (const name of names) {
    w.touch(MARK + name)
    const id = RUNNERS.find((r) => r.name === name)?.id
    if (id) setHold(w, 'stopped', id, { at: isoSeconds(w.now()), why: RESTART_WHY })
  }
  if (!names.length) return
  w.touch('.restarting')
  if (w.has(RESTART)) w.kill(RESTART)
  w.start(RESTART, `LANE= ${w.t}/run-queue.sh restart-wait`)
}

// run-queue.sh restart: the watchdog at once (it never waits for a lane: one may be stuck); each runner that runs gets
// its mark and its stop; the wait for them runs in its own tmux session, pr-watch-restart (the caller never
// waits), started again when an earlier restart's wait still runs: that one runs the earlier files (2026-10-22: the
// wait of 11:49 knew no tests runner, so the restart of 12:33 lost it at 12:56); the new one reads every mark. One you stopped after its item (its stop there, no mark of an earlier restart) gets no mark: it ends
// and stays stopped (2026-10-09: two runners stopped for the night started again at every tools ship; the
// maintainer: "they should've been, I wanted only build to work"). Nothing while stopped by the dev board's Stop
export function restart(w: ControlWorld) {
  if (w.there(STOPPED)) return w.print('stopped by you: start starts everything on the new files')
  if (w.has(WATCHDOG)) watchdogAgain(w)
  testsAgain(w)
  errorsAgain(w)
  healthAgain(w)
  const found = RUNNERS.filter((r) => w.has(r.name))
  if (!found.length) return w.print('no runner runs: run-queue.sh start starts them')
  const stays = found.filter((r) => heldOf(w, r.id).held === 'stopped' && !w.there(MARK + r.name))
  const again = found.filter((r) => !stays.includes(r))
  askRestart(w, again.map((r) => r.name))
  const names = (rs: readonly { name: string }[]) => rs.map((r) => r.name).join(' ')
  w.print([again.length ? `restarts after its item: ${names(again)}` : '',
    stays.length ? `stays stopped: ${names(stays)}` : ''].filter(Boolean).join(' · '))
}

// One look at a marked runner: true while it is still on its item. One that runs on without its stop was started
// meanwhile: let be once it was seen so twice (once may be the old one, ending this moment)
function waits(w: ControlWorld, mark: string, name: string): boolean {
  const id = RUNNERS.find((r) => r.name === name)?.id
  if (!id || heldOf(w, id).held === 'stopped') {
    if (w.read(mark)) w.write(mark, '')             // only then: a stop meanwhile may have taken the mark away
    return true
  }
  if (w.read(mark)) {
    w.remove(mark)
    return false
  }
  w.write(mark, 'running')
  return true
}

// run-queue.sh restart-wait: each marked runner starts again once its session ended; then the watchdog on the new
// files, unless its doctor works now
export function restartWait(w: ControlWorld) {
  for (let left = true; left;) {
    left = false
    for (const mark of w.named(MARK)) {
      if (!w.there(mark)) continue                  // taken away meanwhile by a stop: it stays stopped
      const name = mark.slice(MARK.length)
      if (w.has(name)) {
        if (waits(w, mark, name)) left = true
        continue
      }
      if (RUNNERS.some((r) => r.name === name)) startRunner(w, name)
      w.remove(mark)
    }
    if (left) w.sleep(LOOK)
  }
  watchdogAgain(w)
  testsAgain(w)
  w.remove('.restarting')
}
