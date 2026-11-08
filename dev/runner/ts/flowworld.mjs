// The flow watch's world (runner/ts/flowlook.ts), read for real: PR Watch's tables and moves through prw (`prw tables
// --json`, `prw state moves --since <day> --json`), and one line of words to a Claude session by its name. The
// session's record is the live one in ~/.claude/sessions/*.json with that name (its process runs); the message goes as
// bin/core/messenger.py sends one (the same words, in the same safe way): one short `claude -p` on Haiku with
// SendMessage and nothing else, to the session's own socket, in the tools' state folder. No AI runs when nothing is told.
import { spawnSync } from 'node:child_process'
import { readdirSync, realpathSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { DEV } from './flow.ts'
import { alive, appConfig, firstLine, folders, PRW, prwJson, readText } from './world.mjs'

const STATES_LIMIT = 60                             // seconds a prw read has
const SEND_LIMIT = 120                              // seconds a send has
const TOOLS = ['SendMessage', 'ToolSearch']         // all the messenger has
const PROMPT = (socket, name, text) => `You are pr-watch's messenger. Do only this. Send exactly the message between the ` +
  `two lines of dashes below, unchanged, with SendMessage to "uds:${socket}" (the Claude session ${name}); use that ` +
  'address as it is, never a name. Load SendMessage with ToolSearch first when it is deferred. Then print one line and ' +
  'nothing else: SENT; or HELD and the delivery notice, when it says the message waits for an approval; or FAILED and ' +
  `why.\n-----\n${text}\n-----`

const realOf = (path) => {
  try {
    return realpathSync(path)
  } catch {
    return path
  }
}

// The socket of the newest live session called <name>; '' when none runs. The dev chat (DEV) takes the name of its
// topic, so it is the newest live one whose folder is the clone (the item topic-files)
function socketOf(name, dir) {
  const clone = name === DEV ? realOf(folders().repo) : ''
  let found = null
  try {
    for (const file of readdirSync(dir).filter((n) => n.endsWith('.json'))) {
      let row = null
      try {
        row = JSON.parse(readText(join(dir, file)))
      } catch {
        continue
      }
      if ((clone ? realOf(row?.cwd ?? '') === clone : row?.name === name) && row.messagingSocketPath && alive(row.pid) && (!found || row.updatedAt > found.updatedAt)) found = row
    }
  } catch {
    return ''
  }
  return found?.messagingSocketPath ?? ''
}

// The message sent to the session by <name>; <folder>: where the run is. { status: sent | unreached | failed, why }
export function tellSession(name, text, folder, dir = join(homedir(), '.claude', 'sessions')) {
  const socket = socketOf(name, dir)
  if (!socket) return { status: 'unreached', why: `no live session named ${name}` }
  const ran = spawnSync('claude', ['-p', PROMPT(socket, name, text), '--name', 'Dev tools · flow watch', '--model', 'haiku',
    '--tools', TOOLS.join(','), '--allowedTools', ...TOOLS, '--permission-mode', 'dontAsk', '--strict-mcp-config',
    '--safe-mode'], { cwd: folder, encoding: 'utf8', timeout: SEND_LIMIT * 1000, stdio: ['ignore', 'pipe', 'pipe'] })
  const lines = (ran.stdout ?? '').split('\n').map((l) => l.trim().replace(/^[*`>#\- ]+|[*`]+$/g, '')).filter(Boolean)
  const said = lines.reverse().find((l) => /^(SENT|HELD|FAILED)\b/i.test(l))
  if (said && !/^FAILED/i.test(said)) return { status: 'sent', why: '' }
  const why = said?.replace(/^FAILED\W*/i, '') || ran.error?.message || firstLine(ran.stderr ?? '') || lines[0] || `exit ${ran.status}`
  return { status: 'failed', why: why.slice(0, 200) }
}

// The FlowWorld of runner/ts/flowlook.ts; <f>: the folders (world.mjs's), <prw>: PR Watch's command, <home>: whose
// app settings say whether checks are Manual
export function flowWorld(f, prw = PRW, home = process.env.HOME ?? '') {
  return {
    manualChecks: () => appConfig(home)?.check_interval === 0,
    tables: () => prwJson(['tables', '--json'], STATES_LIMIT, prw),
    moves: (since) => prwJson(['state', 'moves', '--since', since, '--json'], STATES_LIMIT, prw),
    tell: (name, text) => tellSession(name, text, f.s),
  }
}
