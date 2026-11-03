// What the plugin's tests share: the stubs that stand for Claude Code's engine (the clone's files, the session records in
// ~/.claude/sessions, the processes it runs, the answer to a question), and the session start. Nothing real runs. The
// reader's own tests give it a fake world instead (world.ts).
import { mock } from 'claude-code/testing'
import type { Engine } from 'claude-code/testing'
import type { On } from 'claude-code'

export const HOME = '/Users/dev'
export const WS = HOME + '/code'                  // where the clone sits
export const CLONE = WS + '/pr-watch'
export const TOOLS = CLONE + '/dev'
export const SESSIONS = HOME + '/.claude/sessions'
export const ME = 'this-session'                  // $.session.id()
// What fs.stat finds: the clone (its own .git folder, dev/run-queue.sh)
const KINDS: Record<string, 'file' | 'dir'> = { [CLONE + '/.git']: 'dir', [TOOLS + '/run-queue.sh']: 'file' }

// One record of ~/.claude/sessions: what the stubs hand back
export type SessionRecord = { pid?: number; sessionId?: string; name?: string; nameSource?: string; cwd?: string }

type Options = {
  ask?: string                              // the answer to a question (unset: the first option)
  sessions?: SessionRecord[]; gone?: number[]    // the records in ~/.claude/sessions; the pids whose process ended
  open?: { exit: number; stderr?: string }  // what `run-queue.sh board-window` does (unset: it opens)
  root?: string                             // $.session.root(), where the session started ('' unset: only the folder it is in counts)
}
export type Calls = { runs: string[][]; registered: string[]; toasts: string[]; asked: string[]; renamed: string[] }

// The stubs every test needs
export function stubs(on: On, opts: Options = {}) {
  const calls: Calls = { runs: [], registered: [], toasts: [], asked: [], renamed: [] }
  const ok = (stdout: string, exitCode = 0, stderr = '') =>
    ({ value: { exitCode, stdout, stderr, isStdoutTruncated: false, isStderrTruncated: false } })
  on('fs.read', (_, e) => {
    const record = opts.sessions?.find((r) => e.path === SESSIONS + '/' + r.pid + '.json')
    if (!record) throw new Error('no such file: ' + e.path)
    return { value: JSON.stringify(record) } as never
  })
  on('fs.stat', ($, e) => {
    const kind = KINDS[e.path]
    if (!kind) throw new Error('no such file: ' + e.path)
    return { value: { kind, size: 1, mtimeMs: 0, isLink: false } } as never
  })
  on('fs.list', ($, e) => {
    if (!opts.sessions || e.path !== SESSIONS) throw new Error('no such folder: ' + e.path)
    return { value: opts.sessions.map((r) => ({ name: r.pid + '.json', kind: 'file', size: 1, mtimeMs: 0, isLink: false })) } as never
  })
  on('session.id', () => ({ value: ME }) as never)
  on('session.root', () => ({ value: opts.root ?? '' }) as never)
  on('command.run', { command: 'rename' }, ($, e) => {
    calls.renamed.push(e.args)
    return { text: '' }
  })
  const clock = mock.clock(on)
  mock.env(on, { HOME })
  on('session.start', ($, e) => ({ cwd: e.cwd }))
  on('command.register', ($, e) => {
    calls.registered.push(e.name)
    return { value: { command: e.name } }
  })
  on('process.run', ($, e) => {
    const argv = [...e.argv]
    calls.runs.push(argv)
    if (argv[0] === '/bin/ps') {                    // ps -o pid= -p <pids>: the ones whose process runs
      const live = String(argv[4]).split(',').filter((p) => !(opts.gone || []).includes(Number(p)))
      return ok(live.map((p) => '  ' + p + '\n').join(''), live.length ? 0 : 1)
    }
    if (argv[2] === 'board-window' && opts.open) return ok('', opts.open.exit, opts.open.stderr || '')
    return ok('')
  })
  on('ui.toast', ($, e) => {
    calls.toasts.push(e.text)
    return { value: undefined }
  })
  on('ui.log', () => ({ value: undefined }))
  on('tool.call', ($, e) => {
    if (e.tool !== 'AskUserQuestion') return { result: '' } as never
    const q = (e as unknown as { questions: { question: string; options: { label: string }[] }[] }).questions[0]
    calls.asked.push(q?.question || '')
    return { result: { answers: { [q?.question || '']: opts.ask ?? q?.options[0]?.label ?? '' } } } as never
  })
  return { calls, clock }
}

export async function start($: Engine, cwd = CLONE, isInteractive = true) {
  await $.session.start({ surface: 'terminal', isInteractive, cwd } as never)
}
