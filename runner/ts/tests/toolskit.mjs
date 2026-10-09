// A made-up tools runner for the tests of runner/ts/toolsloop.ts and toolsland.ts: each step it took, in order, in
// w.steps; each queue.log line in w.said; each Tools In flight call in w.flights; the seconds it slept in w.slept. What
// it answers comes from its fields, which a test changes before the call. Everything goes well unless a test says
// otherwise.
import { NO_RESET } from '../limitwait.ts'

export const T = '/t'
export const WT = '/t.wt/runner'
export const STOP = '/s/STOP-tools'

export function toolsKit() {
  const step = (s) => w.steps.push(s)
  const w = {
    t: T, wt: WT, stop: STOP,
    steps: [], said: [], flights: [], tasks: [], slept: 0,
    items: [],                                       // the first item at each look, its title or { title, text } (a
                                                     // title alone: its text too); none left: STOP comes
    unread: [],                                      // the line it cannot read at each look; none left: none
    sessions: [],                                    // each session's end ({ result, limited, offline, stop })
    checks: [],                                      // each check: true passed; none left: passed
    passed: true,                                    // the last check's
    gates: [],                                       // the usage gate at each look; none left: open
    gateFiles: [],                                   // state/gate.json at each look; none left: '' (unchanged)
    branch: '',                                      // the worktree's branch
    branches: [],                                    // the branches there are
    fresh: true,                                     // a new worktree was made
    dirtyFiles: [], aheadCount: 1, onMainNow: true, clash: null,
    unders: [],                                      // main under the branch at each merge; none left: true
    lives: [], owns: [],                             // the live folder's branch and own edits at each look
    merges: [],                                      // each merge ({ ok, said }); none left: it went
    merged: false,
    changed: ['devboard/x.ts'],                      // the files the merge changed
    since: ['runner/x.ts'],                          // the files changed in the worktree since its check passed; null:
                                                     // git failed
    editLooks: 0,                                    // looks while someone edits work.md in the live folder
    written: false, writes: true, found: true, committed: true, busy: false, sorted: [],
    restartMarks: false, stopping: false, idling: false,
    restartSaid: '',                                 // run-queue.sh restart's line
    came: (file) => file === STOP && w.stopping,
    stopped: () => '',
    paused: () => false,
    red: () => null,
    say: (line) => w.said.push(line),
    sleep: (s) => {
      w.slept += s
    },
    unstop: () => step('unstop'),
    gate: () => w.gates.shift() ?? true,
    gateFile: () => w.gateFiles.shift() ?? '',
    flight: (args) => w.flights.push(args.join(' ')),
    session: async (task, label) => {
      step(`session ${label}`)
      w.tasks.push(task)
      const end = { result: '', answer: '/t/sessions/a.txt', limited: false, offline: false, limitWait: NO_RESET,
        ...w.sessions.shift() }
      if (end.stop) w.stopping = true
      return end
    },
    prompt: () => 'PROMPT\n',
    read: () => (w.passed ? 'ok    tests\nALL BOARD CHECKS PASSED (fake)\n' : 'FAIL  tests\nFAILED: tests types\n'),
    head: (dir) => (dir === WT ? 'wthead0000' : 'main000000'),
    idle: () => w.idling,
    setIdle: (on) => {
      w.idling = on
    },
    workEdited: () => (w.editLooks > 0 ? (w.editLooks--, true) : w.written),
    workBusy: () => w.busy,
    sortWork: () => w.sorted,
    restoreWork: () => step('restore work.md'),
    commitWork: (message) => {
      step(`commit ${message}`)
      if (w.committed) w.written = false
      return w.committed
    },
    toolsWork: (args) => {
      step(`tools-work ${args.join(' · ')}`)
      w.written = w.writes
      return w.found
    },
    firstItem: () => {
      const item = w.items.shift()
      if (item === undefined) w.stopping = true
      return typeof item === 'object' ? item : { title: item ?? '', text: item ?? '' }
    },
    unreadLine: () => w.unread.shift() ?? '',
    branchExists: (branch) => w.branches.includes(branch),
    freshTree: (branch) => (step(`fresh tree ${branch}`), w.fresh),
    dropTree: (branch) => step(`drop tree${branch ? ` ${branch}` : ''}`),
    deleteBranch: (branch) => step(`delete ${branch}`),
    keepLeft: () => step('keep left'),
    branchNow: () => w.branch,
    checkoutBranch: (branch) => {
      step(`checkout ${branch}`)
      w.branch = branch
    },
    dirty: () => w.dirtyFiles,
    ahead: () => w.aheadCount,
    onMain: () => w.onMainNow,
    rebaseOnMain: () => (step('rebase'), w.clash),
    check: () => {
      step('check')
      w.passed = w.checks.shift() ?? true
      return w.passed
    },
    mainSha: () => (w.merged ? 'merged0000' : 'main000000'),
    liveBranch: () => w.lives.shift() ?? 'main',
    mainUnder: () => w.unders.shift() ?? true,
    changedOnBranch: () => w.changed,
    ownEdits: () => w.owns.shift() ?? [],
    hold: () => step('hold'),
    letGo: () => step('let go'),
    mergeFF: (branch) => {
      const merge = w.merges.shift() ?? { ok: true, said: '' }
      if (merge.ok) step(`merge ${branch}`)
      w.merged = merge.ok
      return merge
    },
    changedBetween: () => w.changed,
    changedSince: () => w.since,
    firstAfter: () => 'first00000',
    subject: () => 'The item',
    body: () => 'What it did,\nin *plain* words.\n\nCo-Authored-By: Someone <s@example.com>\n',
    restart: () => {
      step('restart')
      return w.restartSaid
    },
    restarting: () => w.restartMarks,
  }
  return w
}
