// run-queue.sh live <answer file> [<label>]: a headless Claude or Antigravity session's stream, read from stdin, as one
// line per step on the screen, in state/live.log and in <answer file>.live; its session id (conversation id) in <answer
// file>.sid, the model, effort and key source of Claude's init event in .model, .effort and .apikeysource, Antigravity's
// tokens so far in .tokens (the total at the end), and its final answer in <answer file> (runner/ts/live.ts says each). runner/ts/sessionworld.mjs runs it beside claude as node cli.mjs live <answer>
// <label>, the command line the board and the watchdog find a runner session by (devboard reader/procs.ts)
import { appendFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { createInterface } from 'node:readline'
import { spend } from '../apicredit.mjs'
import { hm } from '../../../devboard/hooks/reader/clock.ts'
import { agyStep, isAgy, lastLine, stepLine, stepsOf } from '../live.ts'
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
  let tokens = 0                                      // Antigravity's, summed over the steps (the result gives the total)
  let keyed = false                                   // the session runs on the API credit: its cost is counted
  for await (const raw of lines) {
    let event
    try {
      event = JSON.parse(raw)
    } catch {
      continue
    }
    if (!event || typeof event !== 'object' || Array.isArray(event)) continue
    if (isAgy(event)) {                                   // Antigravity's: its conversation id goes in .sid too
      const got = event.event === 'result' ? event.result : event.event === 'init' ? event : event.step_update
      const id = got?.conversation_id
      if (id && id !== sid) writeFileSync(answerFile + '.sid', (sid = id) + '\n')
      const step = event.event === 'step_update' ? agyStep(event, parent) : null
      if (step) say(...step)
      if (event.event === 'init') writeFileSync(answerFile + '.tokens', '0\n')   // the board's row: tokens so far
      const used = event.step_update?.usage?.total_tokens
      if (typeof used === 'number') writeFileSync(answerFile + '.tokens', `${(tokens += used)}\n`)
      if (event.event === 'result') {
        answer = got.response ? pyStr(got.response) : ''
        writeFileSync(answerFile + '.tokens', `${got.usage?.total_tokens ?? 0}\n`)
      }
      continue
    }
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
