// The build loop's world (runner/ts/buildloop.ts and inbox.ts), read and written for real: git in ../pr-watch and its
// build folder; the queue folder (dev/queue/<lane>/, queuedir.mjs) with the tools queue-migrate and groom; the usage
// tool's gate; the daily groom (groomworld.mjs) and docs sweep (docsweepworld.mjs); a build session in ../pr-watch; the ship
// beside the next build, in a node of its own; the replay and the park (shipworld.mjs); what the build folder has
// uncommitted kept on a branch before each build (keepwork.mjs); a cloud build (cloudworld.mjs). Its folders and its
// STOP file: world.mjs's folders(); what else the lane has of its own (its list and queue folder) from LANE.
import { spawn } from 'node:child_process'
import { closeSync, existsSync, mkdirSync, mkdtempSync, openSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { sameTitle } from '../../devboard/hooks/reader/items.ts'
import { order } from '../../devboard/hooks/reader/order.ts'
import { liveRequest, nowFile, parseNow } from './buildnow.ts'
import { cloudWorld } from './cloudworld.mjs'
import { docsDay } from './docsweep.ts'
import { docsWorld } from './docsweepworld.mjs'
import { groomOn } from './groom.ts'
import { groomWorld } from './groomworld.mjs'
import { partFile } from './names.ts'
import { keepWork } from './keepwork.mjs'
import { park } from './park.ts'
import { planWorld } from './planworld.mjs'
import { bugsWorld } from './bugswait.mjs'
import * as queuedir from './queuedir.mjs'
import { added as addedFiles, titleOf } from './queuedir.ts'
import { replay } from './rebase.ts'
import { sessionIn } from './sessionworld.mjs'
import { shipWorld } from './shipworld.mjs'
import { failingOf } from './testbatch.ts'
import { passWorld } from './waitsworld.mjs'
import { exited, firstLine, git, gitOk, gitOut, isDir, logLines, quietGit, readText, runTests, sayer, tool, toolLogged }
  from './world.mjs'

const CLI = fileURLToPath(new URL('./cli.mjs', import.meta.url))
const AGAIN = 120                                    // seconds before a ship whose node failed is started again

// What the feature runner, the bug runner and the tests runner each have of their own: the list's name, the queue
// folder and the idle mark
const laneOf = (f) => ({
  bugs: { list: 'Bugs', idle: '.bugs-idle', folder: 'bugs' },
  testfix: { list: 'Queue', idle: '.testfix-idle', folder: 'tests' },
}[f.lane] ?? { list: 'Queue', idle: '.bugs-idle', folder: 'app' })

// A node's first error line in what it said on stderr
const firstError = (text) =>
  (text.split('\n').find((l) => /^[A-Za-z]*Error|^usage/.test(l)) ?? firstLine(text)).slice(0, 200)

// ship <sha> in a node of its own, beside the next build (bash's ( ship "$sha" ) &), <title> its item's title as its
// build started (a park finds the item by it): its one-line answer once it gave one (shipped, parked, stopping; a
// session's answer file when its node died in it). Node failing before: said once, started again in 2 min; a wrong
// call is not; its node gone (an nvm update): '', the runner stops and the watchdog's doctor settles the item. <how>:
// node, the part and the wait, for the tests
export async function shipBeside(say, sha, title, how = { node: process.execPath, cli: CLI, again: AGAIN }, past = false) {
  const dir = mkdtempSync(join(tmpdir(), 'ship.'))
  const [end, errs] = [join(dir, 'answer'), join(dir, 'err')]
  try {
    for (let said = ''; ;) {
      const err = openSync(errs, 'w')               // a file, not a pipe: the loop may sleep while it runs
      const child = spawn(how.node, ['--no-warnings', how.cli, 'ship', sha, end, title],
        { stdio: ['inherit', 'inherit', err], env: past ? { ...process.env, BUILD_NOW: '1' } : process.env })
      closeSync(err)
      const code = await exited(child)
      const answer = readText(end).split('\n')[0]
      if (code === 0 || code === 2 || answer) return answer
      const trouble = code === 127 ? `ship: no node at ${how.node} any more`
        : `ship failed in node (${code}): ${firstError(readText(errs))}`
      if (trouble !== said) say(`  ${trouble}`)
      if (code === 127) return ''
      said = trouble
      await new Promise((again) => setTimeout(again, how.again * 1000))
    }
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

// The SaveWorld of runner/ts/inbox.ts: a base pushed alone (Stop's end in stop.ts); the loop takes its fetch and main
export function saveWorld(f) {
  return {
    fetch: () => {
      quietGit(f.repo, 'fetch', '-q', 'origin')
    },
    onMain: (sha) => gitOk(f.repo, 'merge-base', '--is-ancestor', sha, 'origin/main'),
    parentOf: (sha) => gitOut(f.repo, 'rev-parse', '-q', '--verify', `${sha}^`),
    mainHead: () => gitOut(f.repo, 'rev-parse', 'origin/main'),
    changedIn: (sha) => splitLines(gitOut(f.repo, 'diff', '--name-only', `${sha}^`, sha)),
    pushMain: (sha) => quietGit(f.repo, 'push', '-q', 'origin', `${sha}:main`),
    say: sayer(f),
  }
}

// The BuildWorld of runner/ts/buildloop.ts
export function buildWorld(f, shipHow = undefined) {
  const lane = laneOf(f)
  const pass = passWorld(f, lane.idle)               // the bug and tests runners wait for an item; the feature runner ends
  const shipping = shipWorld(f)
  const testfix = f.lane === 'testfix'               // no groom session and no docs sweep: its items are the tests job's
  const runner = (name) => join(f.t, 'runner', name)
  const fl = lane.folder
  const seenFile = join(f.s, `queue-seen-${fl}.json`)
  let folderAdded = []
  const shipTitles = new Set()                        // the titles the loop gave to ship, till it answers: hidden from the next pick
  const turnNow = () => {
    try {
      const key = fl === 'app' ? 'queue' : fl === 'tests' ? 'testfix' : fl
      return Number(JSON.parse(readText(join(f.s, 'queue-turns.json')))[key]) || 0
    } catch {
      return 0
    }
  }
  return {
    ...pass,
    ...bugsWorld(f),
    ...saveWorld(f),
    ...planWorld(f),
    ...cloudWorld(f, f.repo, f.dev),
    lane: f.lane,
    dev: f.dev,
    list: lane.list,
    devTree: () => {
      if (!isDir(f.dev)) git(f.repo, 'worktree', 'add', '-q', '--detach', f.dev, 'origin/main')
    },
    groom: testfix ? async () => {} : (list, added) => groomOn(groomWorld(f, 'queues'), list, folderAdded.splice(0)),
    docs: testfix ? async () => {} : () => docsDay(docsWorld(f)),
    // the hand-dropped items and the remove files, into the queue folder
    applyInbox: () => {
      toolLogged(f.log, 'queue-migrate', fl)
      toolLogged(f.log, 'queuedir', 'sync')
      const all = queuedir.items(fl)
      let seen = null
      try { seen = JSON.parse(readText(seenFile)) } catch {}
      writeFileSync(seenFile, JSON.stringify(all.map((x) => x.name)))
      folderAdded = Array.isArray(seen) ? addedFiles(all, seen).map((x) => titleOf(x.text)) : []
      return { ok: true, out: '' }
    },
    turn: (item) => {
      toolLogged(f.log, 'groom', 'turn', join(f.t, 'queue', fl), lane.list.toLowerCase(), item)
    },
    subject: (sha) => gitOut(f.repo, 'log', '-1', '--format=%s', sha),
    subjects: (from, to) => splitLines(gitOut(f.repo, 'log', '--reverse', '--format=%s', `${from}..${to}`)),
    // the tests runner's recheck: the item's tests alone in the build folder at <sha>; the ones still failing, null when no
    // test ran (a folder with leftovers is not touched)
    recheck: (sha, tests) => {
      if (gitOut(f.dev, 'status', '--porcelain') || !gitOk(f.dev, 'checkout', '-q', '--detach', sha)) return null
      const log = join(f.t, 'sessions', `recheck-${sha.slice(0, 7)}.log`)
      const ran = runTests(log, f.dev, tests, { TEST_JOBS: '4' })
      return existsSync(log) ? failingOf(tests, logLines(log), ran.status) : null
    },
    dropItem: (title, why) => {                      // the queue folder moves it to parked/
      toolLogged(f.log, 'queuedir', 'drop', fl, title, why)
    },
    queueBase: (sha) => writeFileSync(join(f.s, `.queue-base${f.lane ? `-${f.lane}` : ''}`), sha + '\n'),
    workAt: (sha) => {                               // the queue folder's items as a list, minus the ones in flight
      const inFlight = sha !== gitOut(f.repo, 'rev-parse', 'origin/main')
        ? splitLines(gitOut(f.repo, 'log', '--format=%s', `origin/main..${sha}`)) : []
      const files = queuedir.items(fl).filter((i) => !inFlight.some((s) => sameTitle(titleOf(i.text), s)) &&
        ![...shipTitles].some((s) => sameTitle(titleOf(i.text), s)))
      const sorted = order(files.map((i) => i.text.trim().split('\n')), turnNow(), new Date())
      const body = sorted.map((idx, n) => {
        const lines = files[idx].text.trim().split('\n')
        return [`${n + 1}. ${lines[0]}`, ...lines.slice(1).map((l) => (l ? `   ${l}` : ''))].join('\n')
      }).join('\n')
      return `## ${lane.list} (in order)\n\n${body ? body + '\n' : ''}`
    },
    pull: () => {
      quietGit(f.repo, 'pull', '-q', '--ff-only')
    },
    itemSpec: (item) => {
      const texts = item.split(' · ').map((t) => {
        const name = queuedir.find(fl, t)
        return name ? readText(queuedir.pathOf(fl, name)).trim() : ''
      }).filter(Boolean)
      return texts.length ? `${item}\n\n${texts.join('\n\n')}` : item
    },
    // the build and its ship
    prompt: () => readText(runner('prompt.md')),
    testLater: () => existsSync(join(f.s, '.test-later')),
    session: sessionIn(f, f.repo, f.stop),
    ship: (sha, title, past = false) => {
      shipTitles.add(title)
      return shipBeside(pass.say, sha, title, shipHow, past).finally(() => shipTitles.delete(title))
    },
    lastShipped: () => readText(f.shipped).trim(),
    replay: (dir, sha, onto, from) => replay(shipping, dir, sha, onto, from),
    park: (sha, why, title) => park(shipping, sha, why, title),
    partPath: (item) => {                           // where a build writes its item's new text (a part built)
      mkdirSync(join(f.s, 'items'), { recursive: true })
      const part = partFile(f.s, fl, item)
      rmSync(part, { force: true })                 // an earlier build's file must not mark this one's ship
      return part
    },
    // build now (buildnow.ts): the lane's request while its item is queued and not being shipped; started; gone
    nowItem: () => liveRequest({ read: (n) => readText(join(f.s, n)), remove: (n) => rmSync(join(f.s, n), { force: true }) },
      f.pauses, queuedir.items(fl).map((i) => i.name), (title) => [...shipTitles].some((s) => sameTitle(s, title))),
    nowStart: () => {
      const r = parseNow(readText(join(f.s, nowFile(f.pauses))))
      if (r) writeFileSync(join(f.s, nowFile(f.pauses)), JSON.stringify({ ...r, started: true }) + '\n')
    },
    nowClear: () => rmSync(join(f.s, nowFile(f.pauses)), { force: true }),
    keepWork,
    setAside: (base) => {
      git(f.dev, 'stash', '-q', '-u')
      git(f.dev, 'checkout', '-q', '--detach', base)
    },
  }
}
