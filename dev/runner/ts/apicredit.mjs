// state/api-credit.json and the flag state/api-key.on, read and written (runner/ts/apicredit.ts says what is in it):
// the board's switch (run-queue.sh api-credit on|off), a keyed session's cost, the fallback's "used up"
import { existsSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { parse, plus, turnedOn, usedUp } from './apicredit.ts'

const file = (stateDir) => join(stateDir, 'api-credit.json')

export function readCredit(stateDir) {
  try {
    return parse(JSON.parse(readFileSync(file(stateDir), 'utf8')))
  } catch {
    return parse(undefined)                          // none, or no JSON: the start
  }
}

function save(stateDir, credit) {
  writeFileSync(file(stateDir) + '.tmp', JSON.stringify(credit, null, 1) + '\n')
  renameSync(file(stateDir) + '.tmp', file(stateDir))   // whole, for the board's read
}

// The switch on (the flag, the record from now) or off (no flag)
export function setSwitch(stateDir, on, now = new Date()) {
  const flag = join(stateDir, 'api-key.on')
  if (!on) return rmSync(flag, { force: true })
  save(stateDir, turnedOn(readCredit(stateDir), now.toISOString()))
  writeFileSync(flag, 'x')
}

// A keyed session cost <usd>: added while the switch is on
export function spend(stateDir, usd, now = new Date()) {
  if (existsSync(join(stateDir, 'api-key.on'))) save(stateDir, plus(readCredit(stateDir), usd, now.toISOString()))
}

// The credit ran out at <now>: the record says when (the flag is taken off by apikey.mjs)
export const markUsedUp = (stateDir, now = new Date()) => save(stateDir, usedUp(readCredit(stateDir), now.toISOString()))
