// The tools runner's world (runner/ts/toolsloop.ts and toolsland.ts), read and written for real: git in the pr-watch
// repo, whose dev/ the tools are (the live folder: the clone the runners run from) and the item's worktree of it
// (../pr-watch-work/tools); main as GitHub has it (origin/main), pushed to under the ship lock; the queue, the item
// files of dev/queue/tools/ (queuedir.mjs: its own branch, main never moves); the tools tools-flight and groom; the usage gate (tool usage); dev/devboard/check.sh; the land lock; a Claude session
// in the worktree; run-queue.sh restart; the rebase on main (clashworld.mjs). Its
// folders: world.mjs's folders(). Every git path it hands the pure parts is the tools' own, from the tools root (git's
// --relative): files outside dev/ are pr-watch's, never the tools'.
import { spawnSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, readdirSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { ymdhm } from '../../devboard/hooks/reader/clock.ts'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { takeCargoLock } from './cargoworld.mjs'
import { runWithRerun } from './checkparts.mjs'
import { pageTests } from './covered.ts'
import { clashWorld } from './clashworld.mjs'
import { groomOn } from './groom.ts'
import { groomWorld } from './groomworld.mjs'
import { tellSession } from './flowworld.mjs'
import { hold } from './hold.ts'
import { doneIds, filesIn, onceTo, partTexts } from './item.mjs'
import { liveWaitWorld } from './livewait.mjs'
import { lockWorld } from './lockworld.mjs'
import { partFile } from './names.ts'
import { notesToMain } from './notesworld.mjs'
import { planWorld } from './planworld.mjs'
import { added, firstOf, titleOf, unreadable } from './queuedir.ts'
import { sessionIn } from './sessionworld.mjs'
import { passWorld, vipWorld } from './waitsworld.mjs'
import { bugWorld, firstLine, git, gitOk, gitOut, intoLog, isDir, ownEnv, quietGit, readText, runInto, tool, toolLogged }
  from './world.mjs'

const TOOLS_TREE = 'tools'                         // the tools runner's item, a work folder (Stop keeps it: control/stop.rs)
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
  const land = join(f.s, '.tools-land.lock')        // held from the push to the clone taking it: Stop now lets it
  const ship = join(f.s, '.ship.lock')              // finish; the ship lock: every runner's pushes take turns
  const queue = join(t, 'queue', 'tools')            // the queue: one item per file, .item or a pair
  const seenFile = join(f.s, 'queue-seen-tools.json')   // the files the groom has looked at
  const holdShipLock = () => hold(lockWorld(f), ship, String(process.pid), { who: f.who, what: 'push of a tools change',
    next: 'pushes a tools change' })
  const letGoShipLock = () => rmSync(ship, { recursive: true, force: true })
  const pass = passWorld(f, '.tools-idle')
  const runner = (name, ...args) => toolLogged(f.log, name, ...args)   // a tool (tools/<name>.mjs), its errors in queue.log
  const logged = (dir, ...args) =>                  // git, its errors in queue.log, as bash's 2>>"$LOG"
    intoLog(f.log, (fd) => spawnSync('/usr/bin/git', ['-C', dir, ...args], { stdio: ['ignore', 'ignore', fd] }).status === 0)
  const relative = (dir, ...args) => splitLines(gitOut(dir, 'diff', '--name-only', '--no-renames', `--relative=${own}`,
    ...args))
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
  const stem = (name) => name.replace(/\.(item|json)$/, '')   // a file's name without its extension
  const files = (sync = false) => {                 // the queue's files as read now (sync: hand-written ones committed, the
    if (sync) runner('queuedir', 'sync')          // branch pulled and pushed first)
    return filesIn(join(t, 'queue'), queue, onceTo(f.log)).map((i) => ({ name: i.file, text: i.text }))   // a pair as its old text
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
    return partFile(f.s, 'tools', item)
  }
  // VIP (vip.ts): the marks while their items are queued; a tools item lands inside the loop, so none is shipping
  const vip = vipWorld(f, () => files().map((x) => ({ name: stem(x.name), text: x.text })), () => false)
  return {
    ...pass,
    ...planWorld(f),
    ...liveWaitWorld(f, (line) => tellSession('pr-watch-dev', line, f.s)),   // why the clone waits, on the board and told
    agyOn: () => tool('settings', f.lane, '--source').out === 'antigravity',   // the lane runs on Antigravity (its pick, the switch on, no refusal wait ahead): no usage gate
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
    // the queue: the item files of dev/queue/tools/, the first by the queue rule
    firstItem: () => {
      const mine = files()
      const first = firstOf(mine, turnNow(), new Date(), doneIds(join(t, 'queue')), partTexts(join(t, 'queue'), mine))
      return first ?? { name: '', title: '', text: '' }
    },
    vipItem: () => {                                // the first mark's file as firstItem gives it, null when none
      const mark = vip.vipItem()
      const file = mark && files().find((x) => stem(x.name) === mark.item)
      return file ? firstOf([file], 0, new Date(), doneIds(join(t, 'queue')), partTexts(join(t, 'queue'), [file])) : null   // a need not done still holds it
    },
    vipDone: (name) => vip.vipDone(stem(name)),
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
        'queue-add', name.replace(/\.item$/, ''), join(dir, name), '--lane', 'tools'],
        { encoding: 'utf8', env: { ...process.env, QUEUE_NO_FOLD: '1' } })   // a runner's add asks no fold question
      const why = ran.status === 0 ? '' : firstLine((ran.stderr ?? '').trim().split('\n').pop() ?? '') || 'queue-add failed'
      mkdirSync(join(dir, 'done'), { recursive: true })
      renameSync(join(dir, name), join(dir, 'done', why ? name + '.failed' : name))
      return why
    },
    newItems: () => {                               // the titles of the files added since the last look
      const all = files(true).map((x) => ({ ...x, name: stem(x.name) }))   // by stem: a file turned into a pair is not new
      const seen = json(seenFile, null)
      writeFileSync(seenFile, JSON.stringify(all.map((x) => x.name)))
      return seen ? added(all, seen.map(stem)).map((x) => titleOf(x.text)) : []   // the first look only notes the files there are
    },
    turn: (item) => {
      runner('groom', 'turn', queue, 'queue', item)
    },
    itemText: (item) => fileOf(item)?.text ?? '',
    itemPath: (item) => {                           // the item's file in the queue, '' when it is not there
      const file = fileOf(item)
      return file ? join(queue, file.name) : ''
    },
    partPath,
    dropPart: (item) => rmSync(partPath(item), { force: true }),
    queueDone: (item, sha) => inQueue(item, (name) => runner('queuedir', 'done', 'tools', name, sha)),   // to done/tools/
    queuePart: (item, file, sha) => inQueue(item, (name) => runner('queuedir', 'replace', 'tools', name, file, sha)),   // new text
    queueParked: (item, why) => inQueue(item, (name) => runner('queuedir', 'park', 'tools', name, why)),   // to parked/tools/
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
    pageTests: () => pageTests(splitLines(gitOut(wt, 'diff', '--name-only', '--no-renames', '--diff-filter=AM',
      `${MAIN}...HEAD`)), (p) => readText(join(wt, p)) || null),
    onMain: () => gitOk(wt, 'merge-base', '--is-ancestor', MAIN, 'HEAD'),
    ...clashWorld(wt, inTree(), MAIN, pass.say),   // the rebase on main, a clash in the board's version settled
    // the check in two runs, one log: all but the window; then the window's cargo tests, under the cargo lock
    check: (log) => {
      const how = { cwd: inTree(), env: ownEnv() }
      const run = (parts, to, flag) => runInto(to, './devboard/check.sh', ['--no-update', ...parts], how, flag).status
      const flaky = (parts) => {                    // a part that failed, then passed alone: one line each in flaky.log
        const at = ymdhm(new Date())
        const sha = gitOut(wt, 'rev-parse', '--short=7', 'HEAD')
        for (const p of parts) bugWorld(f).flaky(`${at} ${sha} check-part:${p}\n`)
        pass.say(`  check part(s) ${parts.join(' ')} failed, then passed alone: named in flaky.log`)
      }
      const first = runWithRerun(run, ['tests', 'types', 'plugin', 'readers', 'runner', 'strings'], log, 'w', flaky)
      runner('tools-flight', 'check', '--if', 'check', '--note', 'waits for the cargo lock')   // the board says the wait
      const free = takeCargoLock(f, 'devboard window tests', log)
      runner('tools-flight', 'check', '--if', 'check', '--note', "the runner's own check")
      try {
        return runWithRerun(run, ['window'], log, 'a', flaky) && first
      } finally {
        free()
      }
    },
    // the landing: the push, under the land lock and the ship lock
    hold: () => hold(lockWorld(f), land, String(process.pid),   // its holder: this node, so a node that died lets go
      { who: f.who, what: 'tools item onto main', next: 'puts its item on main' }),
    letGo: () => rmSync(land, { recursive: true, force: true }),
    holdShip: holdShipLock,
    letGoShip: letGoShipLock,
    push: () => quietGit(wt, 'push', '-q', 'origin', 'HEAD:main'),
    changedSince: (sha) => {
      const diff = git(wt, 'diff', '--name-only', '--no-renames', `--relative=${own}`, sha, 'HEAD')
      return diff.status === 0 ? splitLines(diff.stdout ?? '') : null
    },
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
