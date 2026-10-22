// run-queue.sh ship-docs <worktree> [--changelog FILE] [--remove "Item title."] [--in-progress TEXT]: a queue item's
// docs applied at push time, in its build folder (runner/ts/shipdocs.ts says each option). Exit status 0 when it
// went; 1 with what it refuses on stderr, nothing written
import { shipDocs } from '../shipdocs.ts'
import { shipDocsWorld } from '../shipdocsworld.mjs'

export function main([wt, ...args]) {
  if (wt === undefined) throw new Error('usage: run-queue.sh ship-docs <worktree> [--changelog FILE] [--remove "Item title."] ' +
    '[--in-progress TEXT]')
  const refused = shipDocs(shipDocsWorld(wt), wt, args)
  if (!refused) return 0
  console.error(refused)
  return 1
}
