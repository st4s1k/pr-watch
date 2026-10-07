// The runners' restart on new files (it was run-queue.sh's restart and restart_wait; the tools runner asks for it after
// it merged runner files): each runner that runs stops after its item and starts again as soon as its session ended;
// the board says "restarts after this item", never "stopping" or "stopped". One that does not run stays as it is.
// Pure: the runner's world comes in as a ControlWorld, the real one from commands.mjs (controlworld.mjs).
import { RESTART, RUNNERS, startRunner, startWatchdog, WATCHDOG, type ControlWorld } from './control.ts'

export const LOOK = 3                               // seconds between two looks at the runners that end
const MARK = '.restart-'                            // state/.restart-<tmux session>: that runner restarts

// run-queue.sh restart: each runner that runs gets its mark and its STOP file; the wait for them runs in its own tmux
// session, pr-watch-restart (the caller never waits). Nothing while stopped by the dev board's Stop
export function restart(w: ControlWorld) {
  if (w.there('STOPPED')) return w.print('stopped by you: start starts everything on the new files')
  const found = RUNNERS.filter((r) => w.has(r.name))
  if (!found.length) return w.print('no runner runs: run-queue.sh start starts them')
  for (const r of found) {
    w.touch(MARK + r.name)
    w.touch(r.stop)
  }
  w.touch('.restarting')
  if (!w.has(RESTART)) w.start(RESTART, `LANE= ${w.t}/run-queue.sh restart-wait`)
  w.print(`restarts after its item: ${found.map((r) => r.name).join(' ')}`)
}

// One look at a marked runner: true while it is still on its item. One that runs on without its STOP file was started
// meanwhile: let be once it was seen so twice (once may be the old one, ending this moment)
function waits(w: ControlWorld, mark: string, name: string): boolean {
  const stop = RUNNERS.find((r) => r.name === name)?.stop
  if (!stop || w.there(stop)) {
    w.write(mark, '')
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
// files (it may have ended on the runner's "stopped (STOP file)"), unless its doctor works now
export function restartWait(w: ControlWorld) {
  for (let left = true; left;) {
    left = false
    for (const mark of w.named(MARK)) {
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
  if (!w.running(`${w.t}/runner/live.py [^ ]*-doctor.txt doctor`)) w.kill(WATCHDOG)
  startWatchdog(w)
  w.remove('.restarting')
}
