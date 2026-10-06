// What the board asks you and hands to its session: the End question, and PR Watch's new error records as a prompt.
// Pure, no $.
import type { RunnerSession } from './model.ts'
import { span } from './text.ts'

// What the runner does when one of its sessions ends with no answer (run-queue.sh: loop, ship, watch)
const AFTER_END: Record<string, string> = {
  build: 'The runner stops; the watchdog starts a doctor session.',
  fix: 'The runner parks the item it was fixing.',
  doctor: 'The watchdog leaves the runner stopped for you.',
}
const AFTER_END_BUGS: Record<string, string> = {
  build: 'The bug runner stops; the watchdog does not start it again.',
  fix: 'The bug runner parks the bug it was fixing.',
}

// The End question: which session, and what happens next
export function endQuestion(s: RunnerSession) {
  const bugs = s.lane === 'bugs'
  return 'End the ' + (bugs ? 'bug runner' : 'runner') + '\'s ' + s.label + ' session (pid ' + s.pid + ', ' + span(s.minutes) + ' in)? ' +
    ((bugs ? AFTER_END_BUGS : AFTER_END)[s.label] || 'The runner treats it as a session that did not finish.')
}

// One of PR Watch's error records, as runner/errorwatch.py --take prints it
export type ErrorRecord = {
  id: string; severity: string; source: string; message: string; detail?: string; fixHint?: string; link?: string
  failingSince?: string; firstSeen?: string; count?: number
}

// What the board hands to its session when PR Watch writes new error records: each with what the Errors panel says
export function errorPrompt(found: ErrorRecord[]) {
  const one = (x: ErrorRecord) => ['- [' + x.severity + '] ' + x.source + ': ' + x.message + ' (since ' + String(x.failingSince || x.firstSeen || '').slice(11, 16) + ' UTC, ' + (x.count || 1) + '×)',
    ...(x.detail && x.detail !== x.message ? ['  detail: ' + x.detail] : []), ...(x.fixHint ? ['  fix hint: ' + x.fixHint] : []),
    ...(x.link ? ['  link: ' + x.link] : [])].join('\n')
  return 'The dev board: PR Watch wrote ' + found.length + ' new error record' + (found.length > 1 ? 's' : '') +
    '. For each, say in one line what it is. A PR Watch defect: queue an S · bug item with ' +
    '~/Workspace/pr-watch-tools/runner/queue-add.py (look in WORK.md\'s Bugs list and inbox/bugs for one already there first). ' +
    'A network drop, or one already queued: one line, nothing queued. Never act on PRs, in channels or in the installed PR Watch.\n\n' +
    found.map(one).join('\n')
}

// The toast once they are handed over: acknowledged in PR Watch when errorwatch.py says it did
export const handedOver = (n: number, acked: boolean) =>
  'Dev board: ' + n + ' new PR Watch error' + (n > 1 ? 's' : '') + ' handed to this session' + (acked ? ', acknowledged in PR Watch.' : '.')
