// The runner, by node: run-queue.sh and runner/tools-runner.sh hand their arguments here (runner/ts.sh's run_node).
//   node cli.mjs help               every command, part and tool with what it does (their `help`); <name> --help: one alone
//   node cli.mjs <command> <args>   one of run-queue.sh's commands (commands.mjs): start, stop, the loops, the shipping
//   node cli.mjs <part> <args>      one of the runner's parts alone (parts.mjs), by hand
//   node cli.mjs <tool> <args>      one of the dev side's tools (tools/<tool>.mjs: groom, queue-propose, ...), its
//                                   own arguments; hooks, skills and sessions call it as run-queue.sh <tool> <args>
// The runner's folders come from where this file is, $HOME and the lane (LANE; world.mjs). A wrong call says how and
// exits 2; node failing says its error in one line, never a traceback, and exits 1 (failed, below).
import { existsSync, mkdirSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { migrateLanes } from './lanestate.mjs'
import { hand, handed } from './rusttool.mjs'

const [name = '', ...args] = process.argv.slice(2)
mkdirSync(new URL('../../state/', import.meta.url), { recursive: true })   // the tools root's state/ (world.mjs's f.s)

// The old mark files (.watchdog-seen-*, .shipped-*, ...) moved into the lane files, once; with it the plans of items
// that shipped before their plans went are removed, and queue.log says so. Nothing to do once done: one readdir
const root = process.env.PR_WATCH_TOOLS || fileURLToPath(new URL('../..', import.meta.url))   // the tools root
const moved = migrateLanes(join(root, 'state'))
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
  const named = usage.match(/<[^<>]+>|\[[^[\]]+\]/g) ?? []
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

// A tool's usage text ({ args, help }): its own file, loaded for it alone
// (one that does not load is said, so one broken tool never hides the others' help)
const usageOf = async (n) => {
  try {
    return (await import(new URL(`${n}.mjs`, TOOLS).href)).USAGE
  } catch (error) {
    return { args: '...', help: `does not load: ${errorLine(error)}` }
  }
}

// One block of the help: the call, then what it does, indented
const helpBlock = (prefix, name, { args, help }) =>
  [`${prefix} ${name} ${args}`.trimEnd(), ...help.split('\n').map((l) => `      ${l}`)].join('\n')
const HELP = { args: '', help: 'every command, part and tool and what it does; <name> --help: that one alone.' }
// The devboard's own commands are Rust's (board-window/src/cmds/): run-queue.sh forwards them, this names them
const MOVED = { args: '', help: 'gate-set, lane-mark, endsession, set-setting, api-credit, antigravity, usage, progress, health-check, tools-flight, live,\n' +
  'overlap, groom-check, source, buildcost, limit-alert, egui-version, screenguard, session-size-reminder, changelog-merge, ratchet-merge, side-by-side,\n' +
  'queuedir (every verb of it), queue-add, unpark, inbox-take, groom (turn, begin, drop, move, words, summary),\n' +
  'docsweep (begin, drift, picture, queue), the runners\' switches (pause, resume, pause-at, status, start-<runner>, start-tests,\n' +
  'stop-<runner>, stop-tests, stop-errors, unwatch), the starts (start, boot, restart, restart-wait), the stops (stop, stop-all, stop-wait), health-loop, origin-lock, health, vip, unvip, part-built, park, release, ship-docs and prw-dev run in Rust\n' +
  'and are not listed here: run-queue.sh forwards them to prw-dev run <command>, which says what each does.' }

// Every block: the commands, the parts, the tools
async function helpBlocks(commands, parts) {
  const tool = async (n) => helpBlock('run-queue.sh', n, await usageOf(n))
  return [
    helpBlock('run-queue.sh', 'help', HELP),
    ...Object.entries(commands).map(([n, c]) => helpBlock('run-queue.sh', n, c)),
    ...Object.entries(parts).map(([n, c]) => helpBlock('node runner/ts/cli.mjs', n, c)),
    ...(await Promise.all(tools().map(tool))),
    helpBlock('prw-dev run', 'help', MOVED),
  ]
}

// The wrong-call text: one line each, and where to read what each does
const usage = async (commands, parts) => [
  ...Object.entries(commands).map(([n, c]) => `run-queue.sh ${n} ${c.args}`),
  ...Object.entries(parts).map(([n, c]) => `node runner/ts/cli.mjs ${n} ${c.args}`),
  ...(await Promise.all(tools().map(async (n) => `run-queue.sh ${n} ${(await usageOf(n)).args}`))),
].map((l, i) => `${i ? '       ' : 'usage: '}${l.trim()}`).join('\n') + '\n       run-queue.sh help: what each does'

try {
  const asked = args.length === 1 && args[0] === '--help'   // <name> --help: that one's block alone
  if (handed(name, args)) process.exitCode = hand(name, args, root)   // the Rust program's: its words go to prw-dev run <name>
  else if (isTool) {
    if (asked) console.log(helpBlock('run-queue.sh', name, await usageOf(name)))
    else {
      const { main } = await import(toolFile.href)
      const code = await main(args)
      process.exitCode = typeof code === 'number' ? code : 0
    }
  } else {
    const { COMMANDS } = await import('./commands.mjs')   // imported here: a part that does not load is said too
    const { PARTS } = await import('./parts.mjs')
    const known = Object.hasOwn(COMMANDS, name) ? COMMANDS[name] : Object.hasOwn(PARTS, name) ? PARTS[name] : null
    if (name === 'help' && !args.length) console.log((await helpBlocks(COMMANDS, PARTS)).join('\n'))
    else if (known && asked) console.log(helpBlock(Object.hasOwn(COMMANDS, name) ? 'run-queue.sh' : 'node runner/ts/cli.mjs', name, known))
    else if (!known || !fits(known.args, args)) {
      console.error(await usage(COMMANDS, PARTS))
      process.exitCode = 2
    } else {
      const code = await known.run(args)
      process.exitCode = typeof code === 'number' ? code : 0
    }
  }
} catch (error) {
  await failed(error)
}
