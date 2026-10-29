// run-queue.sh live <answer file> [<label>]: a headless Claude session's stream, read from stdin, as one line per step
// on the screen, in state/live.log and in <answer file>.live; its session id in <answer file>.sid, the model, effort
// and key source of its init event in .model, .effort and .apikeysource, and its final answer in <answer file>
// (runner/ts/live.ts says each). runner/ts/sessionworld.mjs runs it beside claude as node cli.mjs live <answer>
// <label>, the command line the board and the watchdog find a runner session by (devboard reader/procs.ts)
import { appendFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { createInterface } from 'node:readline'
import { spend } from '../apicredit.mjs'
import { hm } from '../../../devboard/hooks/reader/clock.ts'
import { lastLine, stepLine, stepsOf } from '../live.ts'
import { pyStr } from '../pyform.ts'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '<answer file> [<label>]',
  help: "a headless Claude session's stream, read from stdin, as one line per step on the screen, in state/live.log and in <answer file>.live;\n" +
    'its final answer goes in <answer file>.',
}

// The stream's <lines> (any iterable of them) read to their end; <live>: live.log, <parent>: the folder that holds the
// clone, <print>: the screen
export async function follow(lines, answerFile, label, { live, parent, print = console.log, clock = () => new Date(), spend = () => {} }) {
  const say = (kind, said) => {
    const line = stepLine(hm(clock()), kind, said)
    print(line)
    appendFileSync(live, line + '\n')
    appendFileSync(answerFile + '.live', line + '\n')
  }
  say('start', `${label} session`)
  let answer = ''
  let sid = ''
  let keyed = false                                   // the session runs on the API credit: its cost is counted
  for await (const raw of lines) {
    let event
    try {
      event = JSON.parse(raw)
    } catch {
      continue
    }
    if (!event || typeof event !== 'object' || Array.isArray(event)) continue
    if (event.session_id && event.session_id !== sid) {   // <answer file>.sid: run-queue.sh resumes a session the
      sid = event.session_id                              // network or a pause cut off
      writeFileSync(answerFile + '.sid', sid + '\n')
    }
    if (event.type === 'system' && event.subtype === 'init') {
      keyed = event.apiKeySource === 'ANTHROPIC_API_KEY'
      for (const part of ['model', 'effort', 'apiKeySource']) {   // <answer file>.model, .effort: what "default" runs
        const v = event[part]                                       // on, at what effort
        if (v !== undefined && v !== null && v !== '') writeFileSync(`${answerFile}.${part.toLowerCase()}`, pyStr(v) + '\n')
      }
    }
    if (event.type === 'assistant') for (const [kind, said] of stepsOf(event, parent)) say(kind, said)
    else if (event.type === 'result') {
      answer = event.result ? pyStr(event.result) : ''
      if (keyed && typeof event.total_cost_usd === 'number') spend(event.total_cost_usd)
    }
  }
  writeFileSync(answerFile, answer + '\n')
  say('end', lastLine(answer))
}

export async function main(args) {
  const [answerFile, label = 'session'] = args
  if (!answerFile) throw new Error(`usage: run-queue.sh live ${USAGE.args}`)
  const f = folders()
  await follow(createInterface({ input: process.stdin, crlfDelay: Infinity }), answerFile, label,
    { live: join(f.s, 'live.log'), parent: dirname(f.repo), spend: (usd) => spend(f.s, usd) })
  return 0
}
