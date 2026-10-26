// A made-up tools runner for the tests of runner/ts/toolsloop.ts and toolsland.ts: each step it took, in order, in
// w.steps; each queue.log line in w.said; each Tools In flight call in w.flights; the seconds it slept in w.slept. What
// it answers comes from its fields, which a test changes before the call. Everything goes well unless a test says
// otherwise.
import { NO_RESET } from '../limitwait.ts'
import { asked } from './mackit.mjs'

export const T = '/c/pr-watch/dev'
export const WT = '/c/pr-watch-work/tools'
export const STOP = '/s/STOP-tools'

export function toolsKit() {
  const step = (s) => {
    if (w.steps.push(s) > 5000) throw new Error('a step taken over and over: ' + w.steps.slice(-6).join(' / '))
  }
  const w = {
    t: T, wt: WT, stop: STOP,
    steps: [], said: [], turned: [], grooms: [], flights: [], tasks: [], opts: [], slept: 0,
    plan: 'THE PLAN',                                // what a plan file holds when read
    items: [],                                       // the first item at each look, its title or { title, text, name } (a
                                                     // title alone: its text too); none left: STOP comes
    unread: [],                                      // the file it cannot read at each look; none left: none
    news: [],                                        // the titles of the files added at each look; none left: none
    moves: 0,                                        // the items queue-migrate moves at the loop's start
    part: '',                                        // the new text a build left in its part file ('' none)
    queueSaves: true,                                // the queue folder takes a change (queue.log says when it did not)
    itemFile: '',                                    // the item's file in the queue folder, '' when it is not there
    sessions: [],                                    // each session's end ({ result, limited, offline, stop })
    checks: [],                                      // each check: true passed; none left: passed
    passed: true,                                    // the last check's
    gates: [],                                       // the usage gate at each look; none left: open
    locks: [],                                       // the lock on origin at each look: why it waits; none left: held
    rooms: [],                                       // the gate's room time at each pause; none left: ''
    gateFiles: [],                                   // state/gate.json at each look; none left: '' (unchanged)
    branch: '',                                      // the worktree's branch
    branches: [],                                    // the branches there are
    fresh: true,                                     // a new worktree was made
    trees: true,                                     // a worktree at main was made (a park's, the queue's)
    dirtyFiles: [], aheadCount: 1, onMainNow: true, clash: null,
    stagesNow: ['', '', ''],                         // a file in conflict: before the item, on main, in the item
    clashAfter: null,                                // the files in conflict once a clash was settled; settled: its text
    settled: '',
    mains: [],                                       // main under the worktree's HEAD at each look; none left:
                                                     // onMainNow
    pushes: [],                                      // each push: true it went; none left: it went
    cloneRow: null, told: [], tellWorks: true,       // state/live-wait.json, what pr-watch-dev was told
    takes: [],                                       // the clone taking main at each look ({ waits, moved }); none
                                                     // left: after a push it moved, the files in w.changed; else
                                                     // nothing came
    changed: ['devboard/x.ts'],                      // the tools' files the clone took
    since: ['runner/x.ts'],                          // the files changed in the worktree since its check passed; null:
                                                     // git failed
    editLooks: 0,                                    // looks while someone edits work.md in the worktree
    written: false, writes: true, found: true, committed: true,
    restartMarks: false, stopping: false, idling: false,
    restartSaid: '',                                 // run-queue.sh restart's line
    cloud: false,                                    // the lane's cloud setting
    started: { link: 'https://claude.ai/code/session_01abc', why: '' },   // what claude --cloud said
    remote: {},                                      // origin's branches: each its sha at each look ([] none left: ''),
                                                     // or a sha always
    taken: true,                                     // the cloud's branch taken into the worktree's
    cloudSubject: 'The item',                        // the cloud's top commit's title
    came: (file) => file === STOP && w.stopping,
    stopped: () => '',
    paused: () => false,
    red: () => null,
    macs: [],                                        // the ticket sessions that wait for the Mac at each look (mackit.mjs)
    macWaits: () => asked(w.macs),
    say: (line) => w.said.push(line),
    sleep: (s) => {
      w.slept += s
    },
    unstop: () => step('unstop'),
    gate: () => w.gates.shift() ?? true,
    lock: () => w.locks.shift() ?? '',
    gateFile: () => w.gateFiles.shift() ?? '',
    room: () => w.rooms.shift() ?? '',               // the room time of the gate's note ('' none)
    now: () => new Date(2026, 9, 20, 11, 10),        // Tue 2026-10-20 11:10
    groom: async (added) => w.grooms.push(added),    // the groom after an add: each call's titles
    flight: (args) => w.flights.push(args.join(' ')),
    session: async (task, label, opts = {}) => {
      step(`session ${label}`)
      w.tasks.push(task)
      w.opts.push(opts)
      const end = { result: '', answer: '/t/sessions/a.txt', limited: false, offline: false, credit: false, limitWait: NO_RESET,
        model: 'opus', ...w.sessions.shift() }       // opus: no retry unless a test says another model
      if (end.stop) w.stopping = true
      return end
    },
    prompt: () => 'PROMPT\n',
    planFile: (slug) => `/t/state/plans/tools-${slug}.md`,
    planPrompt: () => 'PLANPROMPT\n',
    read: (path) => path.endsWith('.item') ? w.part : path.endsWith('.md') ? w.plan : (w.passed ? 'ok    tests\nALL BOARD CHECKS PASSED (fake)\n' : 'FAIL  tests\nFAILED: tests types\n'),
    head: (dir) => (dir === WT ? (w.done ? 'done000000' : 'wthead0000') : 'main000000'),
    fetch: () => {},
    mainSha: () => 'main000000',
    idle: () => w.idling,
    codes: ['a'], restarts: 0,                       // the code stamp at each look (the last stays); restarts asked
    code: () => (w.codes.length > 1 ? w.codes.shift() : w.codes[0]),
    restartMe: () => {
      w.restarts++
    },
    setIdle: (on) => {
      w.idling = on
    },
    pauseHere: (item) => (w.pauseHereAt ? item === w.pauseHereAt : false),
    // the queue
    firstItem: () => {
      const item = w.items.shift()
      if (item === undefined) w.stopping = true
      return typeof item === 'object' ? { name: 'x.item', ...item }
        : { name: item ? 'x.item' : '', title: item ?? '', text: item ? `**${item}** *(S · bug)*` : '' }
    },
    unreadLine: () => w.unread.shift() ?? '',
    newItems: () => w.news.shift() ?? [],
    old: [],                                         // the old inbox's files ({ name, title, why }); why: queue-add refuses it
    oldInbox: () => w.old.map(({ name, title }) => ({ name, title })),
    takeOld: (name) => {                             // taken: the file is gone from the old inbox
      step(`take old ${name}`)
      return w.old.splice(w.old.findIndex((x) => x.name === name), 1)[0].why ?? ''
    },
    unarchive: () => (step('unarchive'), w.sorted ?? 'already sorted'),
    migrate: () => (step('migrate'), w.moves > 0),
    turn: (item) => w.turned.push(item),
    itemPath: () => w.itemFile,
    partPath: () => '/t/state/items/tools-x.item',
    dropPart: () => {
      w.part = ''
    },
    queueDone: (item, sha) => (step(`queue done ${item} ${sha}`), w.queueSaves),
    queuePart: (item, file) => (step(`queue part ${item} ${file}`), w.queueSaves),
    queueParked: (item, why) => (step(`queue parked ${item} · ${why}`), w.queueSaves),
    // work.md in the worktree
    workEdited: () => (w.editLooks > 0 ? (w.editLooks--, true) : w.written),
    workTree: () => (step('work tree'), w.trees),
    toolsWork: (args) => {
      step(`tools-work ${args.join(' · ')}`)
      w.written = w.writes
      return w.found
    },
    commitWork: (message) => {
      step(`commit ${message}`)
      if (w.committed) {
        w.written = false
        w.done = true
      }
      return w.committed
    },
    dropTop: () => {
      step('drop top')
      w.done = false
    },
    // the item's worktree and branch
    branchExists: (branch) => w.branches.includes(branch),
    freshTree: (branch) => (step(`fresh tree ${branch}`), w.fresh),
    dropTree: (branch) => step(`drop tree${branch ? ` ${branch}` : ''}`),
    deleteBranch: (branch) => step(`delete ${branch}`),
    cleanTree: () => step('clean tree'),
    keepLeft: () => step('keep left'),
    branchNow: () => w.branch,
    checkoutBranch: (branch) => {
      step(`checkout ${branch}`)
      w.branch = branch
    },
    dirty: () => w.dirtyFiles,
    ahead: () => w.aheadCount,
    onMain: () => w.mains.shift() ?? w.onMainNow,
    rebaseOnMain: () => {                            // rebased: main is under it now; a clash: stopped there
      step('rebase')
      if (!w.clash) w.onMainNow = true
      return w.clash
    },
    stages: () => w.stagesNow,
    merge: (base, main, item) => (main === base || main === item ? item : item === base ? main : null),   // a whole
    settle: (path, text) => {                        // file's change, as git's when only one side made it
      step(`settle ${path}`)
      w.settled = text
      if (!w.clashAfter) w.onMainNow = true
      return w.clashAfter
    },
    giveUp: () => step('give up'),
    check: () => {
      step('check')
      w.passed = w.checks.shift() ?? true
      return w.passed
    },
    // the landing
    hold: () => step('hold'),
    letGo: () => step('let go'),
    holdShip: () => step('hold ship'),
    letGoShip: () => step('let go ship'),
    push: () => {
      const went = w.pushes.shift() ?? true
      step(went ? 'push' : 'push failed')
      w.landed = w.landed || went
      return went
    },
    changedSince: () => w.since,
    firstAfter: () => 'first00000',
    subject: () => (w.fromCloud ? w.cloudSubject : 'The item'),
    body: () => 'What it did,\nin *plain* words.\n\nCo-Authored-By: Someone <s@example.com>\n',
    takeMain: () => {
      const take = w.takes.shift() ?? { waits: '', moved: w.landed ? w.changed : [] }
      if (!take.waits) w.landed = false
      step(take.waits ? `take main waits: ${take.waits}` : 'take main')
      return take
    },
    cloneWaits: (why, behind) => {
      const told = w.cloneRow?.why === why && w.cloneRow.told
      w.cloneRow = { why, behind, told }
      return { since: '14:23', told }
    },
    cloneTold: () => {
      w.cloneRow.told = true
    },
    cloneFree: () => {
      w.cloneRow = null
    },
    tellDev: (line) => {
      w.told.push(line)
      return w.tellWorks
    },
    restart: () => {
      step('restart')
      return w.restartSaid
    },
    restarting: () => w.restartMarks,
    // a cloud build
    cloudOn: () => w.cloud,
    cloudNote: () => 'CLOUD {BRANCH}\n',
    startCloud: (task) => {
      step('start cloud')
      w.tasks.push(task)
      return w.started
    },
    remoteSha: (branch) => {
      const at = w.remote[branch]
      return Array.isArray(at) ? at.shift() ?? '' : at ?? ''
    },
    takeCloud: (cloud) => {                          // (and the sha it came at)
      step(`take ${cloud}`)
      if (w.taken) w.fromCloud = true
      return w.taken
    },
    dropCloud: (cloud) => step(`drop ${cloud}`),
  }
  return w
}
