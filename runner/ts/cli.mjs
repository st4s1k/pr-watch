// The runner, by node: run-queue.sh and runner/tools-runner.sh hand their arguments here (runner/ts.sh's run_node).
//   node cli.mjs <command> <args>   one of run-queue.sh's commands (commands.mjs): start, stop, the loops, the shipping
//   node cli.mjs <part> <args>      one of the runner's parts alone (parts.mjs), by hand
// The runner's folders come from where this file is, $HOME and the lane (LANE; world.mjs). A wrong call says how and
// exits 2; node failing says its error in one line, never a traceback, and exits 1 (failed, below).
import { mkdirSync } from 'node:fs'
import { errorLine } from './untilstop.ts'
import { folders, sayer } from './world.mjs'

const [name = '', ...args] = process.argv.slice(2)
const f = folders()
mkdirSync(f.s, { recursive: true })

// Its arguments fit its usage: each <needed> one given, no more than all of them ([not needed] too)
function fits(usage, given) {
  const named = usage.match(/<[^>]+>|\[[^\]]+\]/g) ?? []
  return given.length >= named.filter((a) => a.startsWith('<')).length && given.length <= named.length
}

// Node failing, in one line, never a traceback: the ship beside the next build (its answer file named) says it itself,
// once, so it goes to stderr; a runner's loop stops, said as its stop, so the watchdog's doctor looks; anything else
// in queue.log. Exit status 1
function failed(error) {
  const line = errorLine(error)
  if (name === 'ship' && args.length === 2) console.error(line)
  else sayer(f)(name === 'loop' ? `stopping: the loop failed in node (${line})` : `  ${name} failed in node: ${line}`)
  process.exit(1)
}
process.on('uncaughtException', failed)             // a promise nobody waited for, failing: the same
process.on('unhandledRejection', failed)

const usage = (commands, parts) => [
  ...Object.entries(commands).map(([n, c]) => `run-queue.sh ${n} ${c.args}`),
  ...Object.entries(parts).map(([n, c]) => `node runner/ts/cli.mjs ${n} ${c.args}`),
].map((l, i) => `${i ? '       ' : 'usage: '}${l.trim()}`).join('\n')

try {
  const { COMMANDS } = await import('./commands.mjs')   // imported here: a part that does not load is said too
  const { PARTS } = await import('./parts.mjs')
  const known = Object.hasOwn(COMMANDS, name) ? COMMANDS[name] : Object.hasOwn(PARTS, name) ? PARTS[name] : null
  if (!known || !fits(known.args, args)) {
    console.error(usage(COMMANDS, PARTS))
    process.exit(2)
  }
  const code = await known.run(args)
  process.exitCode = typeof code === 'number' ? code : 0
} catch (error) {
  failed(error)
}
