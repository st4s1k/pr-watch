// The tools runner's world (runner/ts/toolsloop.ts and toolsland.ts), read and written for real: git in the tools' live
// folder and the item's worktree (../pr-watch-work/tools); runner/tools-work.py, tools-flight.py and
// groom.py; usage.py's gate; devboard/check.sh; the land lock; a Claude session in the worktree; run-queue.sh restart.
// Its folders: world.mjs's folders().
import { spawnSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, readdirSync, rmSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { hold } from './hold.ts'
import { lockWorld } from './lockworld.mjs'
import { sessionIn } from './sessionworld.mjs'
import { TOOLS_TREE } from './stop.ts'
import { passWorld } from './waitsworld.mjs'
import { firstLine, git, gitOk, gitOut, intoLog, isDir, ownEnv, pythonLogged, readText, runInto } from './world.mjs'

const paths = (porcelain) => splitLines(porcelain).map((l) => l.slice(3)).filter(Boolean)   // git status --porcelain's

// The ToolsWorld of runner/ts/toolsloop.ts
export function toolsWorld(f) {
  const { t } = f
  const wt = f.work(TOOLS_TREE)
  const land = join(f.s, '.tools-land.lock')        // held from the merge to the Done line: Stop now lets it finish
  const work = join(t, 'work.md')
  const pass = passWorld(f, '.tools-idle')
  const runner = (name, ...args) => pythonLogged(f.log, join(t, 'runner', name), ...args)   // its errors in queue.log
  const logged = (dir, ...args) =>                  // git, its errors in queue.log, as bash's 2>>"$LOG"
    intoLog(f.log, (fd) => spawnSync('git', ['-C', dir, ...args], { stdio: ['ignore', 'ignore', fd] }).status === 0)
  const workEdited = () => !gitOk(t, 'diff', '--quiet', 'HEAD', '--', 'work.md')
  const dropTree = (branch) => {
    if (isDir(wt) && !gitOk(t, 'worktree', 'remove', '--force', wt)) rmSync(wt, { recursive: true, force: true })
    git(t, 'worktree', 'prune')
    if (branch) git(t, 'branch', '-q', '-D', branch)
  }
  const mainWork = () => git(t, 'show', 'main:work.md').stdout ?? ''   // never an edit in progress
  const readWork = (how, work) => {                 // tools-work.py <how> on that work.md
    const said = spawnSync('/usr/bin/python3', [join(t, 'runner', 'tools-work.py'), how, '-'],
      { input: work, encoding: 'utf8', stdio: ['pipe', 'pipe', 1] })
    return (said.stdout ?? '').trim()
  }
  return {
    ...pass,
    t,
    wt,
    flight: (args) => {
      runner('tools-flight.py', ...args)
    },
    session: sessionIn(f, wt),
    prompt: () => readText(join(t, 'runner', 'prompt-tools.md')),
    read: readText,
    head: (dir) => gitOut(dir, 'rev-parse', 'HEAD'),
    // work.md in the live folder
    workEdited,
    workBusy: () => workEdited() || existsSync(resolve(t, gitOut(t, 'rev-parse', '--git-path', 'MERGE_HEAD'))),
    sortWork: () => {
      const sorted = runner('groom.py', 'sort', work, 'queue')
      return sorted.ok ? splitLines(sorted.out).filter(Boolean) : []
    },
    restoreWork: () => {
      git(t, 'checkout', '-q', 'HEAD', '--', 'work.md')
    },
    commitWork: (message) => logged(t, 'commit', '-q', '-m', message, '--', 'work.md'),
    toolsWork: ([how, ...args]) => runner('tools-work.py', how, work, ...args).ok,
    firstItem: () => {
      const work = mainWork()
      return { title: readWork('first', work), text: readWork('text', work) }
    },
    unreadLine: () => readWork('unread', mainWork()),
    // the item's worktree and branch
    branchExists: (branch) => gitOk(t, 'rev-parse', '-q', '--verify', `refs/heads/${branch}`),
    freshTree: (branch) => {
      dropTree('')
      mkdirSync(dirname(wt), { recursive: true })
      if (!logged(t, 'worktree', 'add', '-q', '-b', branch, wt, 'main')) return false
      try {                                         // git ignores them; tsc needs them
        const types = join('devboard', '.claude-plugin', 'types')
        cpSync(join(t, types), join(wt, types), { recursive: true })
      } catch {
        pass.say('  no devboard/.claude-plugin/types in the live folder: the type check fails until the board is loaded ' +
          'once')
      }
      return true
    },
    dropTree,
    deleteBranch: (branch) => {
      git(t, 'branch', '-q', '-D', branch)
    },
    keepLeft: () => {
      if (!isDir(wt)) return
      git(wt, 'rebase', '--abort')
      if (git(wt, 'status', '--porcelain').stdout && gitOk(wt, 'add', '-A')) {
        logged(wt, 'commit', '-q', '-m', 'Parked: what the session left uncommitted')
      }
    },
    // the check
    branchNow: () => gitOut(wt, 'symbolic-ref', '-q', '--short', 'HEAD'),
    checkoutBranch: (branch) => {
      logged(wt, 'checkout', '-q', '-B', branch)
    },
    dirty: () => paths(git(wt, 'status', '--porcelain').stdout ?? ''),
    ahead: (branch) => Number(gitOut(t, 'rev-list', '--count', `main..${branch}`)) || 0,
    onMain: () => gitOk(wt, 'merge-base', '--is-ancestor', 'main', 'HEAD'),
    rebaseOnMain: () => {
      if (gitOk(wt, 'rebase', '-q', 'main')) return null
      const clash = splitLines(gitOut(wt, 'diff', '--name-only', '--diff-filter=U'))
      git(wt, 'rebase', '--abort')
      return clash
    },
    check: (log) => runInto(log, './devboard/check.sh', ['--no-update'], { cwd: wt, env: ownEnv() }).status === 0,
    // the merge into the live folder
    mainSha: () => gitOut(t, 'rev-parse', 'main'),
    liveBranch: () => gitOut(t, 'symbolic-ref', '-q', '--short', 'HEAD'),
    mainUnder: (branch) => gitOk(t, 'merge-base', '--is-ancestor', 'main', branch),
    changedOnBranch: (branch) => splitLines(gitOut(t, 'diff', '--name-only', 'main', branch)),
    ownEdits: () => paths(git(t, 'status', '--porcelain', '-uall').stdout ?? ''),
    hold: () => hold(lockWorld(f), land, String(process.pid),   // its holder: this node, so a node that died lets go
      { who: f.who, what: 'merge into the tools main', then: 'merges its item into the tools main' }),
    letGo: () => rmSync(land, { recursive: true, force: true }),
    mergeFF: (branch) => {
      const merged = git(t, 'merge', '-q', '--ff-only', branch)
      return { ok: merged.status === 0, said: firstLine((merged.stdout ?? '') + (merged.stderr ?? '')) }
    },
    changedBetween: (a, b) => splitLines(gitOut(t, 'diff', '--name-only', '--no-renames', a, b)),
    changedSince: (sha) => {
      const diff = git(wt, 'diff', '--name-only', '--no-renames', sha, 'HEAD')
      return diff.status === 0 ? splitLines(diff.stdout ?? '') : null
    },
    firstAfter: (from, to) => splitLines(gitOut(t, 'rev-list', '--reverse', `${from}..${to}`))[0] ?? '',
    subject: (sha) => gitOut(t, 'log', '-1', '--format=%s', sha),
    body: (sha) => git(t, 'log', '-1', '--format=%b', sha).stdout ?? '',
    // live
    restart: () => intoLog(f.log, (fd) => spawnSync(join(t, 'run-queue.sh'), ['restart'],
      { stdio: ['ignore', 'pipe', fd], encoding: 'utf8', env: ownEnv() }).stdout?.trim() ?? ''),
    restarting: () => readdirSync(f.s).some((n) => n.startsWith('.restart-')),
  }
}
