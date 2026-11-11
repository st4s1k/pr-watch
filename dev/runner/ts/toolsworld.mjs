// The tools runner's world (runner/ts/toolsloop.ts), read and written for real: git in the pr-watch repo, whose dev/ the
// tools are (the live folder: the clone the runners run from) and the item's worktree of it (../pr-watch-work/tools), made
// at main as GitHub has it (origin/main); the queue, the item files of dev/queue/tools/ (queuedir: its own branch, main
// never moves); the tools tools-flight and groom; the usage gate (tool usage); a Claude session in the worktree. The
// landing is Rust's: the check, the push, the park and the clone's take of main (`tools-land`,
// board-window/src/toolsland/), started here and waited for. Its folders: world.mjs's folders(). `dropTree` and `partPath`
// have a copy there (toolsland/world.rs) until the loop moves too: change both or neither.
import { spawn, spawnSync } from 'node:child_process'
import { cpSync, mkdirSync, readdirSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { doneIds, filesIn, onceTo, partTexts } from './item.mjs'
import { partFile } from './names.ts'
import { planWorld } from './planworld.mjs'
import { added, firstOf, titleOf, unreadable } from './queuedir.ts'
import { groomPart, sessionEnv, sessionIn } from './sessionworld.mjs'
import { passWorld, vipWorld } from './waitsworld.mjs'
import { exited, firstLine, git, gitOk, gitOut, intoLog, isDir, quietGit, readText, tool, toolLogged } from './world.mjs'

const CLI = join(dirname(fileURLToPath(import.meta.url)), 'cli.mjs')
const TOOLS_TREE = 'tools'                         // the tools runner's item, a work folder (Stop keeps it: control/stop.rs)
const MAIN = 'origin/main'                          // main as GitHub has it: the one place every Mac lands on

// The ToolsWorld of runner/ts/toolsloop.ts
export function toolsWorld(f) {
  const { t } = f
  const repo = gitOut(t, 'rev-parse', '--show-toplevel') || f.repo   // the repo the tools are in: the clone
  const wt = f.work(TOOLS_TREE)
  const sub = gitOut(t, 'rev-parse', '--show-prefix').replace(/\/$/, '')   // the tools' folder in the repo: dev
  const inTree = (...p) => join(wt, sub, ...p)       // a tools file in the worktree
  const queue = join(t, 'queue', 'tools')            // the queue: one item per file, .item or a pair
  const seenFile = join(f.s, 'queue-seen-tools.json')   // the files the groom has looked at
  const pass = passWorld(f, '.tools-idle')
  const runner = (name, ...args) => toolLogged(f.log, name, ...args)   // a tool (tools/<name>.mjs), its errors in queue.log
  const logged = (dir, ...args) =>                  // git, its errors in queue.log, as bash's 2>>"$LOG"
    intoLog(f.log, (fd) => spawnSync('/usr/bin/git', ['-C', dir, ...args], { stdio: ['ignore', 'ignore', fd] }).status === 0)
  const dropTree = (branch) => {
    if (isDir(wt) && !gitOk(repo, 'worktree', 'remove', '--force', wt)) rmSync(wt, { recursive: true, force: true })
    git(repo, 'worktree', 'prune')
    if (branch) git(repo, 'branch', '-q', '-D', branch)
  }
  const treeAt = (sha, branch) => {                 // a fresh worktree at <sha>, on the new branch
    dropTree('')
    mkdirSync(dirname(wt), { recursive: true })
    return logged(repo, 'worktree', 'add', '-q', '-b', branch, wt, sha)
  }
  const stem = (name) => name.replace(/\.(item|json)$/, '')   // a file's name without its extension
  const files = (sync = false) => {                 // the queue's files as read now (sync: hand-written ones committed, the
    if (sync) runner('queuedir', 'sync')          // branch pulled and pushed first)
    return filesIn(join(t, 'queue'), queue, onceTo(f.log)).map((i) => ({ name: i.file, text: i.text }))   // a pair as its old text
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
  // The landing's part, `tools-land <words>` (Rust), until it ends. Started with spawn, as the groom's part. An exit that
  // is not 0 stops the loop, so a doctor looks
  const landPart = async (...words) => {
    const code = await exited(spawn(process.execPath, ['--no-warnings', CLI, 'tools-land', ...words], { stdio: 'inherit', env: sessionEnv(f) }))
    if (code !== 0) throw new Error(`the landing's part failed in prw-dev (exit ${code})`)
  }
  // VIP (vip.ts): the marks while their items are queued; a tools item lands inside the loop, so none is shipping
  const vip = vipWorld(f, () => files().map((x) => ({ name: stem(x.name), text: x.text })), () => false)
  return {
    ...pass,
    ...planWorld(f),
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
    groom: (added) => groomPart(f, 'tools')('tools', added),
    oldInbox: () => {                               // the old tools inbox: files sessions still write there
      const dir = join(t, 'inbox', 'tools')
      return (isDir(dir) ? readdirSync(dir) : []).filter((n) => n.endsWith('.item')).sort()
        .map((name) => ({ name, title: titleOf(readText(join(dir, name))) }))
    },
    takeOld: (name) => {                            // through queue-add; its why is its last line on stderr
      const dir = join(t, 'inbox', 'tools')
      const ran = spawnSync(process.execPath, ['--no-warnings', CLI, 'queue-add', name.replace(/\.item$/, ''), join(dir, name), '--lane', 'tools'],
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
    partPath,
    dropPart: (item) => rmSync(partPath(item), { force: true }),
    // the item's worktree and branch
    branchExists: (branch) => gitOk(repo, 'rev-parse', '-q', '--verify', `refs/heads/${branch}`),
    freshTree: (branch) => {
      quietGit(repo, 'fetch', '-q', 'origin')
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
    // the landing, in Rust
    land: (item, branch) => landPart('land', item, branch),
    parkItem: (item, branch, why) => landPart('park', item, branch, why),
    settleLive: () => landPart('settle'),
  }
}
