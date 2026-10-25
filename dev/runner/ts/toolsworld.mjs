// The tools runner's world (runner/ts/toolsloop.ts and toolsland.ts), read and written for real: git in the pr-watch
// repo, whose dev/ the tools are (the live folder: the clone the runners run from) and the item's worktree of it
// (../pr-watch-work/tools); main as GitHub has it (origin/main), pushed to under the ship lock; the queue, the item
// files of dev/queue/tools/ (queuedir.mjs: its own branch, main never moves); the tools tools-work,
// tools-flight, queue-migrate and groom; the usage gate (tool usage); dev/devboard/check.sh; the land lock; a Claude session
// in the worktree; run-queue.sh restart; the rebase on main (clashworld.mjs); a cloud build (cloudworld.mjs). Its
// folders: world.mjs's folders(). Every git path it hands the pure parts is the tools' own, from the tools root (git's
// --relative): files outside dev/ are pr-watch's, never the tools'.
import { spawnSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, readdirSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { clashWorld } from './clashworld.mjs'
import { cloudWorld } from './cloudworld.mjs'
import { groomOn } from './groom.ts'
import { groomWorld } from './groomworld.mjs'
import { tellSession } from './flowworld.mjs'
import { hold } from './hold.ts'
import { liveWaitWorld } from './livewait.mjs'
import { lockWorld } from './lockworld.mjs'
import { slugOf } from './names.ts'
import { notesToMain } from './notesworld.mjs'
import { planWorld } from './planworld.mjs'
import { added, firstOf, titleOf, unreadable } from './queuedir.ts'
import { sessionIn } from './sessionworld.mjs'
import { TOOLS_TREE } from './stop.ts'
import { passWorld } from './waitsworld.mjs'
import { firstLine, git, gitOk, gitOut, intoLog, isDir, ownEnv, quietGit, readText, runInto, toolLogged }
  from './world.mjs'

const MAIN = 'origin/main'                          // main as GitHub has it: the one place every Mac lands on
const paths = (porcelain) => splitLines(porcelain).map((l) => l.slice(3)).filter(Boolean)   // git status --porcelain's

// The ToolsWorld of runner/ts/toolsloop.ts
export function toolsWorld(f) {
  const { t } = f
  const repo = gitOut(t, 'rev-parse', '--show-toplevel') || f.repo   // the repo the tools are in: the clone
  const wt = f.work(TOOLS_TREE)
  const sub = gitOut(t, 'rev-parse', '--show-prefix').replace(/\/$/, '')   // the tools' folder in the repo: dev
  const own = sub || '.'
  const inTree = (...p) => join(wt, sub, ...p)       // a tools file in the worktree
  const land = join(f.s, '.tools-land.lock')        // held from the Done line to the clone taking it: Stop now lets it
  const ship = join(f.s, '.ship.lock')              // finish; the ship lock: every runner's pushes take turns
  const queue = join(t, 'queue', 'tools')            // the queue: one .item file per item
  const seenFile = join(f.s, 'queue-seen-tools.json')   // the files the groom has looked at
  const holdShipLock = () => hold(lockWorld(f), ship, String(process.pid), { who: f.who, what: 'push of a tools change',
    then: 'pushes a tools change' })
  const letGoShipLock = () => rmSync(ship, { recursive: true, force: true })
  const pass = passWorld(f, '.tools-idle')
  const runner = (name, ...args) => toolLogged(f.log, name, ...args)   // a tool (tools/<name>.mjs), its errors in queue.log
  const logged = (dir, ...args) =>                  // git, its errors in queue.log, as bash's 2>>"$LOG"
    intoLog(f.log, (fd) => spawnSync('git', ['-C', dir, ...args], { stdio: ['ignore', 'ignore', fd] }).status === 0)
  const relative = (dir, ...args) => splitLines(gitOut(dir, 'diff', '--name-only', '--no-renames', `--relative=${own}`,
    ...args))
  const workEdited = () => isDir(wt) && !gitOk(wt, 'diff', '--quiet', 'HEAD', '--', join(own, 'work.md'))
  const dropTree = (branch) => {
    if (isDir(wt) && !gitOk(repo, 'worktree', 'remove', '--force', wt)) rmSync(wt, { recursive: true, force: true })
    git(repo, 'worktree', 'prune')
    if (branch) git(repo, 'branch', '-q', '-D', branch)
  }
  const treeAt = (sha, ...branch) => {              // a fresh worktree at <sha>, on a new branch when named
    dropTree('')
    mkdirSync(dirname(wt), { recursive: true })
    return logged(repo, 'worktree', 'add', '-q', ...(branch.length ? ['-b', branch[0]] : ['--detach']), wt, sha)
  }
  const fetch = () => {
    quietGit(repo, 'fetch', '-q', 'origin')
  }
  const files = (sync = false) => {                 // the queue's files as read now (sync: hand-written ones committed, the
    if (sync) runner('queuedir', 'sync')          // branch pulled and pushed first)
    return (isDir(queue) ? readdirSync(queue) : []).filter((n) => n.endsWith('.item') && !n.startsWith('.')).sort()
      .map((name) => ({ name, text: readText(join(queue, name)) }))
  }
  const fileOf = (item) => files().find((x) => titleOf(x.text) === item)   // the item's file, by the title the runner has
  const inQueue = (item, how) => {                  // <how>(the item's file name) on the queue folder; false when it fails
    const file = fileOf(item)
    if (!file) pass.say(`  no file for "${item}" in the queue folder`)
    return !!file && how(file.name).ok
  }
  const json = (file, empty) => {                   // a state file's record; <empty> when it is not there or not JSON
    try {
      return JSON.parse(readText(file)) ?? empty
    } catch {
      return empty
    }
  }
  const turnNow = () => Number(json(join(f.s, 'queue-turns.json'), {}).tools) || 0   // the lane's slot of the six
  const partPath = (item) => {                      // where a build writes its item's new text (a part built)
    mkdirSync(join(f.s, 'items'), { recursive: true })
    return join(f.s, 'items', `tools-${slugOf(item)}.item`)
  }
  return {
    ...pass,
    ...planWorld(f),
    ...liveWaitWorld(f, (line) => tellSession('pr-watch-dev', line, f.s)),   // why the clone waits, on the board and told
    ...cloudWorld(f, repo, wt),                     // a cloud session builds the item when the lane's setting is on
    t,
    wt,
    flight: (args) => {
      runner('tools-flight', ...args)
    },
    session: (task, label, opts) => sessionIn(f, inTree(), f.stop)(task, label, opts),   // in the worktree's tools: its paths as here
    prompt: () => readText(join(t, 'runner', 'prompt-tools.md')),
    read: readText,
    head: (dir) => gitOut(dir, 'rev-parse', 'HEAD'),
    fetch,
    mainSha: () => gitOut(repo, 'rev-parse', MAIN),
    // the queue: the item files of dev/queue/tools/, the first by the queue rule
    firstItem: () => {
      const first = firstOf(files(), turnNow(), new Date())
      return first ?? { name: '', title: '', text: '' }
    },
    unreadLine: () => unreadable(files()),
    groom: (added) => groomOn(groomWorld(f, 'tools'), 'tools', added),
    oldInbox: () => {                               // the old tools inbox: files sessions still write there
      const dir = join(t, 'inbox', 'tools')
      return (isDir(dir) ? readdirSync(dir) : []).filter((n) => n.endsWith('.item')).sort()
        .map((name) => ({ name, title: titleOf(readText(join(dir, name))) }))
    },
    takeOld: (name) => {                            // through queue-add; its why is its last line on stderr
      const dir = join(t, 'inbox', 'tools')
      const ran = spawnSync(process.execPath, ['--no-warnings', join(dirname(fileURLToPath(import.meta.url)), 'cli.mjs'),
        'queue-add', name.replace(/\.item$/, ''), join(dir, name), '--lane', 'tools'], { encoding: 'utf8' })
      const why = ran.status === 0 ? '' : firstLine((ran.stderr ?? '').trim().split('\n').pop() ?? '') || 'queue-add failed'
      mkdirSync(join(dir, 'done'), { recursive: true })
      renameSync(join(dir, name), join(dir, 'done', why ? name + '.failed' : name))
      return why
    },
    unarchive: () => runner('queue-unarchive').out,   // the old archive sorted: cut items parked, the rest removed
    migrate: () => /^moved /m.test(runner('queue-migrate', 'tools').out),   // the tools' queue out of work.md and the inbox
    newItems: () => {                               // the titles of the files added since the last look
      const all = files(true)
      const seen = json(seenFile, null)
      writeFileSync(seenFile, JSON.stringify(all.map((x) => x.name)))
      return seen ? added(all, seen).map((x) => titleOf(x.text)) : []   // the first look only notes the files there are
    },
    turn: (item) => {
      runner('groom', 'turn', queue, 'queue', item)
    },
    itemPath: (item) => {                           // the item's file in the queue, '' when it is not there
      const file = fileOf(item)
      return file ? join(queue, file.name) : ''
    },
    partPath,
    dropPart: (item) => rmSync(partPath(item), { force: true }),
    queueDone: (item, sha) => inQueue(item, (name) => runner('queuedir', 'done', 'tools', name, sha)),   // to done/tools/
    queuePart: (item, file) => inQueue(item, (name) => runner('queuedir', 'replace', 'tools', name, file)),   // new text
    queueParked: (item, why) => inQueue(item, (name) => runner('queuedir', 'park', 'tools', name, why)),   // to parked/tools/
    // work.md in the worktree
    workEdited,
    workTree: () => treeAt(MAIN),
    toolsWork: ([how, ...args]) => runner('tools-work', how, inTree('work.md'), ...args).ok,
    commitWork: (message) => logged(wt, 'commit', '-q', '-m', message, '--', join(own, 'work.md')),
    dropTop: () => {
      git(wt, 'reset', '-q', '--hard', 'HEAD~1')
    },
    // the item's worktree and branch
    branchExists: (branch) => gitOk(repo, 'rev-parse', '-q', '--verify', `refs/heads/${branch}`),
    freshTree: (branch) => {
      fetch()
      if (!treeAt(MAIN, branch)) return false
      try {                                         // git ignores them; tsc needs them
        const types = join('devboard', '.claude-plugin', 'types')
        cpSync(join(t, types), inTree(types), { recursive: true })
      } catch {
        pass.say('  no devboard/.claude-plugin/types in the live folder: the type check fails until the board is loaded ' +
          'once')
      }
      return true
    },
    dropTree,
    deleteBranch: (branch) => {
      git(repo, 'branch', '-q', '-D', branch)
    },
    cleanTree: () => {                               // a fix cut short left it half done
      if (!isDir(wt)) return
      git(wt, 'rebase', '--abort')
      git(wt, 'reset', '-q', '--hard')
      git(wt, 'clean', '-fdq')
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
    ahead: (branch) => Number(gitOut(repo, 'rev-list', '--count', `${MAIN}..${branch}`)) || 0,
    onMain: () => gitOk(wt, 'merge-base', '--is-ancestor', MAIN, 'HEAD'),
    ...clashWorld(wt, inTree(), MAIN, pass.say),   // the rebase on main, a clash in the board's version settled
    check: (log) => runInto(log, './devboard/check.sh', ['--no-update'], { cwd: inTree(), env: ownEnv() }).status === 0,
    // the landing: the Done line and the push, under the land lock and the ship lock
    hold: () => hold(lockWorld(f), land, String(process.pid),   // its holder: this node, so a node that died lets go
      { who: f.who, what: 'tools item onto main', then: 'puts its item on main' }),
    letGo: () => rmSync(land, { recursive: true, force: true }),
    holdShip: holdShipLock,
    letGoShip: letGoShipLock,
    push: () => quietGit(wt, 'push', '-q', 'origin', 'HEAD:main'),
    changedSince: (sha) => {
      const diff = git(wt, 'diff', '--name-only', '--no-renames', `--relative=${own}`, sha, 'HEAD')
      return diff.status === 0 ? splitLines(diff.stdout ?? '') : null
    },
    firstAfter: (from, to) => splitLines(gitOut(repo, 'rev-list', '--reverse', `${from}..${to}`))[0] ?? '',
    subject: (sha) => gitOut(repo, 'log', '-1', '--format=%s', sha),
    body: (sha) => git(repo, 'log', '-1', '--format=%b', sha).stdout ?? '',
    // the live folder takes main: a fast-forward, never over its own commits or edits. Its own memory and notes it
    // commits and pushes first (notesworld.mjs), unless a runner cuts a release (the next pass does it)
    takeMain: () => {
      const behind = Number(gitOut(repo, 'rev-list', '--count', `HEAD..${MAIN}`)) || 0
      const waits = (why) => ({ waits: why, moved: [], behind })
      if (gitOut(repo, 'symbolic-ref', '-q', '--short', 'HEAD') !== 'main') return waits('the clone is not on main')
      if (gitOk(repo, 'merge-base', '--is-ancestor', MAIN, 'HEAD')) return { waits: '', moved: [], behind: 0 }   // it has main
      if (!gitOk(repo, 'merge-base', '--is-ancestor', 'HEAD', MAIN)) {
        return waits('the clone has commits of its own not on GitHub')
      }
      const before = gitOut(repo, 'rev-parse', 'HEAD')
      if (!existsSync(ship)) {
        holdShipLock()
        try {
          const why = notesToMain(repo, [join(own, 'memory'), join(own, 'notes')], MAIN, f.work('tools-notes'))
          if (why) return waits(why)
        } finally {
          letGoShipLock()
        }
      }
      const coming = splitLines(gitOut(repo, 'diff', '--name-only', 'HEAD', MAIN))
      const mine = paths(git(repo, 'status', '--porcelain', '-uall').stdout ?? '').filter((p) => coming.includes(p))
      if (mine.length) return waits(`your edits to ${mine.slice(0, 5).join(' ')} in the clone`)
      const merged = git(repo, 'merge', '-q', '--ff-only', MAIN)
      if (merged.status !== 0) return waits(firstLine((merged.stdout ?? '') + (merged.stderr ?? '')))
      return { waits: '', moved: relative(repo, before, 'HEAD'), behind: 0 }
    },
    // live
    restart: () => intoLog(f.log, (fd) => spawnSync(join(t, 'run-queue.sh'), ['restart'],
      { stdio: ['ignore', 'pipe', fd], encoding: 'utf8', env: ownEnv() }).stdout?.trim() ?? ''),
    restarting: () => readdirSync(f.s).some((n) => n.startsWith('.restart-')),
  }
}
