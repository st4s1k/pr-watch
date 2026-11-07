// The lanes table: each runner, job and loop once, with every name it goes by (the maintainer, 2026-10-27, "queue the
// lanes table"). Every lane list in runner/ and devboard/ reads it; none spells a lane name by itself (the test
// runner/ts/tests/lanelists.test.mjs). Pure. On disk the state files take the id once moved (LANE_IDS,
// runner/ts/laneids.mjs); in code the columns keep their names until part 3.
//   id       the lane's name here           kind     runner, job (the tests job), loop or queue (a queue folder only)
//   label    as queue.log names it          board    its list's title on the board
//   folder   its queue folder dev/queue/<f>  tmux     its tmux session
//   state    PAUSED-<x>, lane-<x>.json, queue-turns.json and vip keys, the board's list keys
//   session  plan file prefix, a session's .how 2nd line, the watchdog's key
//   env      LANE=, the sessions.json key, the settings key      tag   its lines' tag in queue.log
export const LANE_ROWS = [
  { id: 'app', kind: 'runner', label: 'the runner', board: 'Features', folder: 'app', tmux: 'pr-watch-queue', state: 'queue', session: 'runner', env: '', tag: '' },
  { id: 'bugs', kind: 'runner', label: 'the bug runner', board: 'Bugs', folder: 'bugs', tmux: 'pr-watch-bugs', state: 'bugs', session: 'bugs', env: 'bugs', tag: '[bugs] ' },
  { id: 'tests', kind: 'runner', label: 'the tests runner', board: 'Tests', folder: 'tests', tmux: 'pr-watch-testfix', state: 'testfix', session: 'testfix', env: 'testfix', tag: '[testfix] ' },
  { id: 'tools', kind: 'runner', label: 'the tools runner', board: 'Tools', folder: 'tools', tmux: 'pr-watch-tools-runner', state: 'tools', session: 'tools', env: 'tools', tag: '[tools] ' },
  { id: 'refactor', kind: 'runner', label: 'the Refactor runner', board: 'Refactor', folder: 'refactor', tmux: 'pr-watch-refactor', state: 'refactor', session: 'refactor', env: 'refactor', tag: '[refactor] ' },
  { id: 'suite', kind: 'job', label: 'the tests job', board: null, folder: null, tmux: 'pr-watch-tests', state: 'tests', session: 'tests', env: null, tag: null },
  { id: 'errors', kind: 'loop', label: 'the errors loop', board: null, folder: null, tmux: 'pr-watch-errors', state: 'errors', session: 'errors', env: null, tag: 'errors: ' },
  { id: 'health', kind: 'loop', label: 'the health loop', board: null, folder: null, tmux: 'pr-watch-health', state: 'health', session: 'health', env: null, tag: null },
] as const

export type Row = (typeof LANE_ROWS)[number]
export type LaneId = Row['id']
export type Column = Exclude<keyof Row, 'id' | 'kind'>
export type StateName = NonNullable<Row['state']>
export type SessionName = NonNullable<Row['session']>
export type EnvName = NonNullable<Row['env']>
export type FolderName = NonNullable<Row['folder']>
export type TmuxName = NonNullable<Row['tmux']>

// A row seen as plain strings (the columns' unions are for the callers that want them)
export type Loose = { readonly [K in keyof Row]: string | null }
const ROWS: readonly Loose[] = LANE_ROWS

type Runner = Extract<Row, { kind: 'runner' }>           // a runner has every name
export type RunnerFolder = Runner['folder']
export type RunnerEnv = Runner['env']
export type RunnerState = Runner['state']
export type RunnerSession = Runner['session']
export const RUNNERS = LANE_ROWS.filter((r): r is Runner => r.kind === 'runner')
export const FOLDERS = LANE_ROWS.filter((r): r is Row & { folder: FolderName } => r.folder !== null)

// The row whose column holds that value (undefined: none)
export const laneBy = (column: Column | 'id', value: string): Loose | undefined => ROWS.find((r) => r[column] === value)

// The mark in state/ that the move to the ids is done (it holds the time); absent: the state files keep their old names
export const LANE_IDS = '.lane-ids'

// A code name (state, session or env column) as its id; apply it once to a name, never to an id: idOf('tests') is 'suite'
export const idOf = (name: string) => (laneBy('state', name) ?? laneBy('session', name) ?? laneBy('env', name))?.id ?? name

// A record keyed by lane (queue-turns.json, sessions.json): the value under the name's id, else under the name itself
// (before the move to the ids)
export const keyed = <T>(record: Record<string, T>, name: string): T | undefined => record[idOf(name)] ?? record[name]
