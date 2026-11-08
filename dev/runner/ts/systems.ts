// The three systems' check of one commit, the daily run's (systemsday.ts; the maintainer, 2026-10-29: "all your picks",
// then "yes to all five and the split": a Refactor item ships on this Mac's cargo, Windows and Linux run once a day on
// main's head). A commit that changed a file under crates/ is green only when its run on the private github.com copy is
// green on windows, linux and macos; a system that fails and one that does not answer (a machine that is off, GitHub
// silent: no code can mend that) are each said. A commit that changes nothing under crates/ starts no run. Its lines start
// with "systems <sha7>:", no ship's stage to the watchdog (hang.ts reads two spaces and the sha), and the dev board reads
// "fails on" in them (board-window/src/reader/systems.rs). Pure: the runner's world comes in as a SystemsWorld, the real
// one in systemsworld.mjs.
import { RUST } from './cargo.ts'
import { short } from './names.ts'

export const SYSTEMS = ['windows', 'linux', 'macos']
export const WAIT_MINUTES = 60                      // how long a run may take before a system counts as silent
const SILENT = ['cancelled', 'timed_out']          // a job cut off (the machine went away) says nothing about the code

export type SystemsWorld = {
  changed(sha: string): string[]                    // the files <sha> changed since the last daily run (all of the Rust files when none)
  systems(sha: string, log: string, said?: (system: string, text: string) => void): Record<string, string>   // push the branch, watch the run: each system's conclusion
                                                    // ('success', 'failure', 'cancelled'; '' when it did not answer in time)
  systemsLog(sha: string): string                   // sessions/systems-<sha>.log
  say(line: string): void                           // a queue.log line
}

// The systems that failed or did not answer for <sha> (a cancelled job did not answer), and the log; none when all three are green or no Rust file changed
export function systemsCheck(w: SystemsWorld, sha: string): { bad: string[]; quiet: string[]; log: string } {
  if (!w.changed(sha).some((path) => RUST.test(path))) return { bad: [], quiet: [], log: '' }
  const log = w.systemsLog(sha)
  const at = `systems ${short(sha)}:`
  w.say(`${at} runs on ${SYSTEMS.join(', ')}`)
  const answer = w.systems(sha, log, (system, text) => w.say(`${at} ${system}: ${text}`))
  const quiet = SYSTEMS.filter((s) => !answer[s] || SILENT.includes(answer[s]!))
  const bad = SYSTEMS.filter((s) => !quiet.includes(s) && answer[s] !== 'success')
  if (bad.length) w.say(`${at} fails on ${bad.join(', ')}`)
  if (quiet.length) w.say(`${at} no answer from ${quiet.join(', ')} (log ${log})`)
  if (!bad.length && !quiet.length) w.say(`${at} ${SYSTEMS.join(', ')} green`)
  return { bad, quiet, log: bad.length || quiet.length ? log : '' }
}
