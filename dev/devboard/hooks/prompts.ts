// What the board asks you: the End questions and Clean up's. Pure, no $.
import type { OtherSession, RunnerSession } from './model.ts'
import { span } from './text.ts'

// What the runner does when one of its sessions ends with no answer (run-queue.sh: loop, ship, watch, errors)
const AFTER_END: Record<string, string> = {
  build: 'The runner stops; the watchdog starts a doctor session.',
  fix: 'The runner parks the item it was fixing.',
  doctor: 'The watchdog leaves the runner stopped for you.',
  triage: 'Its error records come again in the next batch.',
  groom: 'The daily groom ends; what it dropped stays, the rest waits for tomorrow.',
  docsweep: 'The daily docs sweep ends; what it found is queued, the rest waits for tomorrow.',
}
const AFTER_END_BUGS: Record<string, string> = {
  build: 'The bug runner stops; the watchdog does not start it again.',
  fix: 'The bug runner parks the bug it was fixing.',
}
const AFTER_END_TOOLS: Record<string, string> = {             // runner/tools-runner.sh: a session with no answer
  build: 'The tools runner parks the item under work.md\'s Waiting for the maintainer; its branch stays.',
  fix: 'The tools runner parks the item it was fixing; its branch stays.',
}

const WHOSE: Record<string, string> = { bugs: 'bug runner', tools: 'tools runner', errors: 'errors loop' }
const AFTER: Record<string, Record<string, string>> = { bugs: AFTER_END_BUGS, tools: AFTER_END_TOOLS }

// The End question: which session, and what happens next
export function endQuestion(s: RunnerSession) {
  return 'End the ' + (WHOSE[s.lane || ''] || 'runner') + '\'s ' + s.label + ' session (pid ' + s.pid + ', ' + span(s.minutes) + ' in)? ' +
    ((AFTER[s.lane || ''] || AFTER_END)[s.label] || 'The runner treats it as a session that did not finish.')
}

// What ending a session of yours leaves: its transcript, so it can be opened again
const LEFT = 'Its transcript stays: claude --resume opens it again.'

// End on one of your sessions, or one elsewhere on this Mac: which, where and how long
export const endOtherQuestion = (o: OtherSession) =>
  'End the session ' + o.name + ' (pid ' + o.pid + ', ' + o.folder + ', ' + o.state + ', ' + span(o.minutes) + ' in)? ' + LEFT

// Clean up: the sessions it ends, one a line
export const cleanQuestion = (list: OtherSession[]) =>
  'End ' + list.length + ' idle session' + (list.length > 1 ? 's' : '') + ' whose name Claude Code made up? ' +
  (list.length > 1 ? 'Their transcripts stay.' : 'Its transcript stays.') + '\n' +
  list.map((o) => '  ' + o.name + ' · ' + o.folder + ' · idle ' + span(o.minutes)).join('\n')
