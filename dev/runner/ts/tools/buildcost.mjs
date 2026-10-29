// run-queue.sh buildcost [since]: each runner build session's own time and cost since that answer-file stamp
// (20261007-0148; usage/buildcost.mjs says each line). The build sessions run in the clone: its Claude Code project folder
import { join } from 'node:path'
import { buildCosts } from '../../../usage/buildcost.mjs'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '[since]',
  help: "each runner build session's own time and cost since that answer-file stamp (like 20261007-0148); usage/buildcost.mjs says each line.",
}

export function main(args) {
  const f = folders()
  const project = join(process.env.HOME ?? '', '.claude', 'projects', f.repo.replace(/[^A-Za-z0-9]/g, '-'))
  for (const line of buildCosts(f.t, project, args[0])) console.log(line)
}
