// The runner, by node: run-queue.sh and runner/tools-runner.sh hand their arguments here (runner/ts.sh's run_node).
//   node cli.mjs <command> <args>   one of run-queue.sh's commands (commands.mjs): start, stop, the loops, the shipping
//   node cli.mjs <part> <args>      one of the runner's parts alone (parts.mjs), by hand
//   node cli.mjs <tool> <args>      one of the dev side's tools (tools/<tool>.mjs: groom, queue-add, usage, ...), its
//                                   own arguments; hooks, skills and sessions call it as run-queue.sh <tool> <args>
// The runner's folders come from where this file is, $HOME and the lane (LANE; world.mjs). A wrong call says how and
// exits 2; node failing says its error in one line, never a traceback, and exits 1 (failed, below).
import { existsSync, mkdirSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { migrateLanes } from './lanestate.mjs'

const [name = '', ...args] = process.argv.slice(2)
mkdirSync(new URL('../../state/', import.meta.url), { recursive: true })   // the tools root's state/ (world.mjs's f.s)

// The old mark files (.watchdog-seen-*, .shipped-*, ...) moved into the lane files, once; with it the plans of items
// that shipped before their plans went are removed, and queue.log says so. Nothing to do once done: one readdir
const moved = migrateLanes(join(process.env.PR_WATCH_TOOLS || fileURLToPath(new URL('../..', import.meta.url)), 'state'))
if (moved) {
  const { dropOldPlans } = await import('./queuedir.mjs')
  const { folders, sayer } = await import('./world.mjs')
  sayer(folders())(`state: ${moved} old marks moved into lane files, ${dropOldPlans()} old plans removed`)
}

// A tool: its own file, loaded alone (a hook runs it on every prompt: no command, part or world is loaded with it)
const TOOLS = new URL('./tools/', import.meta.url)
const toolFile = /^[a-z][a-z0-9-]*$/.test(name) ? new URL(`${name}.mjs`, TOOLS) : null
const isTool = toolFile !== null && existsSync(toolFile)
const tools = () => {
  try {
    return readdirSync(TOOLS).filter((n) => n.endsWith('.mjs')).map((n) => n.slice(0, -4)).sort()
  } catch {
    return []
  }
}

// Its arguments fit its usage: each <needed> one given, no more than all of them ([not needed] too)
function fits(usage, given) {
  const named = usage.match(/<[^>]+>|\[[^\]]+\]/g) ?? []
  return given.length >= named.filter((a) => a.startsWith('<')).length && given.length <= named.length
}

// Node failing, in one line, never a traceback: a tool says it on stderr, as its Python did; the ship beside the next
// build (its answer file named) says it itself, once, so it goes to stderr; a runner's loop stops, said as its stop,
// so the watchdog's doctor looks; anything else in queue.log. Exit status 1
const errorLine = (error) => (String(error).split('\n')[0] ?? '').slice(0, 200)   // untilstop.ts's
async function failed(error) {
  const line = errorLine(error)
  if (isTool || (name === 'ship' && args[1])) console.error(isTool ? `${name}: ${line}` : line)
  else {
    const { folders, sayer } = await import('./world.mjs')
    sayer(folders())(name === 'loop' ? `stopping: the loop failed in node (${line})` : `  ${name} failed in node: ${line}`)
  }
  process.exit(1)
}
process.on('uncaughtException', failed)             // a promise nobody waited for, failing: the same
process.on('unhandledRejection', failed)

const usage = (commands, parts) => [
  ...Object.entries(commands).map(([n, c]) => `run-queue.sh ${n} ${c.args}`),
  ...Object.entries(parts).map(([n, c]) => `node runner/ts/cli.mjs ${n} ${c.args}`),
  ...tools().map((n) => `run-queue.sh ${n} ...   (runner/ts/tools/${n}.mjs)`),
].map((l, i) => `${i ? '       ' : 'usage: '}${l.trim()}`).join('\n')

try {
  if (isTool) {
    const { main } = await import(toolFile.href)
    const code = await main(args)
    process.exitCode = typeof code === 'number' ? code : 0
  } else {
    const { COMMANDS } = await import('./commands.mjs')   // imported here: a part that does not load is said too
    const { PARTS } = await import('./parts.mjs')
    const known = Object.hasOwn(COMMANDS, name) ? COMMANDS[name] : Object.hasOwn(PARTS, name) ? PARTS[name] : null
    if (!known || !fits(known.args, args)) {
      console.error(usage(COMMANDS, PARTS))
      process.exit(2)
    }
    const code = await known.run(args)
    process.exitCode = typeof code === 'number' ? code : 0
  }
} catch (error) {
  await failed(error)
}
