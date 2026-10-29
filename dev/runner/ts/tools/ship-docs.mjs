// run-queue.sh ship-docs <worktree> [--changelog FILE]: a queue item's changelog section applied at push time, in its
// build folder (runner/ts/shipdocs.ts says each option). Exit status 0 when it went; 1 with what it refuses on stderr,
// nothing written
import { shipDocs } from '../shipdocs.ts'
import { shipDocsWorld } from '../shipdocsworld.mjs'

export const USAGE = {
  args: '<worktree> [--changelog FILE]',
  help: "a queue item's changelog section applied at push time, in its build folder. Exit 0 when it went; 1 with what it refuses on stderr.",
}

export function main([wt, ...args]) {
  if (wt === undefined) throw new Error(`usage: run-queue.sh ship-docs ${USAGE.args}`)
  const refused = shipDocs(shipDocsWorld(wt), wt, args)
  if (!refused) return 0
  console.error(refused)
  return 1
}
