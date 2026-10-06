// What the board asks you: the End question. Pure, no $.
import type { RunnerSession } from './model.ts'
import { span } from './text.ts'

// What the runner does when one of its sessions ends with no answer (run-queue.sh: loop, ship, watch, errors)
const AFTER_END: Record<string, string> = {
  build: 'The runner stops; the watchdog starts a doctor session.',
  fix: 'The runner parks the item it was fixing.',
  doctor: 'The watchdog leaves the runner stopped for you.',
  triage: 'Its error records come again in the next batch.',
  groom: 'The weekly groom ends; what it dropped stays, the rest waits for next week.',
}
const AFTER_END_BUGS: Record<string, string> = {
  build: 'The bug runner stops; the watchdog does not start it again.',
  fix: 'The bug runner parks the bug it was fixing.',
}

const WHOSE: Record<string, string> = { bugs: 'bug runner', errors: 'errors loop' }

// The End question: which session, and what happens next
export function endQuestion(s: RunnerSession) {
  const bugs = s.lane === 'bugs'
  return 'End the ' + (WHOSE[s.lane || ''] || 'runner') + '\'s ' + s.label + ' session (pid ' + s.pid + ', ' + span(s.minutes) + ' in)? ' +
    ((bugs ? AFTER_END_BUGS : AFTER_END)[s.label] || 'The runner treats it as a session that did not finish.')
}
