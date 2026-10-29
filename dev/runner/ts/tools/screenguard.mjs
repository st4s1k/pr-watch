// run-queue.sh screenguard: the runner sessions' PreToolUse hook on Bash and Monitor (runner/ts/screenguard.ts says
// what it refuses). Its JSON on stdin; refused: the reason on stderr, exit 2; else, or input it cannot read: exit 0
import { readFileSync } from 'node:fs'
import { guard } from '../screenguard.ts'

export const USAGE = {
  args: '',
  help: "the runner sessions' PreToolUse hook on Bash and Monitor (runner/ts/screenguard.ts says what it refuses). Its JSON on stdin;\n" +
    'refused: the reason on stderr, exit 2.',
}

export function main() {
  let hook
  try {
    hook = JSON.parse(readFileSync(0, 'utf8'))
  } catch {
    return 0
  }
  const why = guard(hook)
  if (!why) return 0
  process.stderr.write(why + '\n')
  return 2
}
