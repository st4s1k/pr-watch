// run-queue.sh health [--json]: the dev side's "am I healthy?" (runner/ts/devhealth.ts; the facts: healthworld.mjs).
// "dev: green" and exit 0, or one line per problem and exit 1. --json: the same lines as {"green", "problems"}.
// (The health loop is run-queue.sh health-loop.) Reads only; no AI.
import { answer } from '../devhealth.ts'
import { facts } from '../healthworld.mjs'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '[--json]',
  help: `green ("dev: green", exit 0), or the dev side's problems, one line each (exit 1); --json: the same as {"green", "problems"}. Reads only.`,
}

export function main(args) {
  if (args.length > 1 || (args.length === 1 && args[0] !== '--json')) {
    console.error(`usage: run-queue.sh health ${USAGE.args}`)
    return 2
  }
  const { text, code } = answer(facts(folders()), args.length === 1)
  console.log(text)
  return code
}
