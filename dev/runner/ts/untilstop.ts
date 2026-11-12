// A loop that runs in node, when node fails in it (it was run-queue.sh's until_stop and common.sh's run_loop): the
// tests job and the errors loop say it once and try again in 2 min, the dev board's Stop meanwhile ending them with
// their words. Pure: the loop's world comes in as a LoopWorld. A runner's loop is Rust's and stops when it fails
// (board-window/src/loops/cmd.rs).
import { NAP, type LoopWorld } from './waits.ts'

// An error in one line, as queue.log says it: "TypeError: x is not a function"
export const errorLine = (error: unknown) => (String(error).split('\n')[0] ?? '').slice(0, 200)

// <run> until it ends by itself; node failing in it: said once while it is the same, then again in 2 min, unless Stop
// came meanwhile: then <words>
export async function untilStop(w: LoopWorld & { say(line: string): void }, what: string, words: string,
  run: () => unknown) {
  for (let said = ''; ;) {
    try {
      await run()
      return
    } catch (error) {
      const trouble = `${what} failed in node: ${errorLine(error)}`
      if (trouble !== said) w.say(`  ${trouble}`)
      said = trouble
    }
    w.nap(NAP)
    if (w.stopped()) return w.say(words)
  }
}
