// A loop that runs in node, when node fails in it (it was run-queue.sh's until_stop and common.sh's run_loop): the
// tests job and the errors loop say it once and try again in 2 min, the dev board's Stop meanwhile ending them with
// their words; a build loop stops, said ("stopping: …"), so a half-built item never builds twice: the watchdog's
// doctor looks (the tools runner's: left for the maintainer). Pure: the loop's world comes in as a LoopWorld.
import type { LoopEnd } from './pass.ts'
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

// A build loop's exit status: 0 when it stopped or its queue is done, 1 when stopping; node failing in it: stopping,
// said
export async function loopExit(say: (line: string) => void, run: () => Promise<LoopEnd>): Promise<number> {
  try {
    return (await run()) === 'stopping' ? 1 : 0
  } catch (error) {
    say(`stopping: the loop failed in node (${errorLine(error)})`)
    return 1
  }
}
