// The build loop's world (runner/ts/buildloop.ts and inbox.ts), read and written for real: git in ../pr-watch and its
// build folder; the queue folder (dev/queue/<lane>/, queuedir.mjs) with the tools inbox-take and groom; the usage
// tool's gate; the daily groom (groomworld.mjs); a build session in ../pr-watch; the ship
// beside the next build, in a node of its own; the replay and the park (shipworld.mjs); what the build folder has
// uncommitted kept on a branch before each build (keepwork.mjs). Its folders and its
// STOP file: world.mjs's folders(); what else the lane has of its own (its list and queue folder) from LANE.
import { spawn, spawnSync } from 'node:child_process'
import { appendFileSync, closeSync, mkdirSync, mkdtempSync, openSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { inboxItem, sameTitle } from '../../devboard/hooks/reader/items.ts'
import { keyed, laneBy } from '../../devboard/hooks/reader/lanetable.ts'
import { order } from '../../devboard/hooks/reader/order.ts'
import { takenBy } from './builders.ts'
import { nextestFilter } from './cargo.ts'
import { CARGO } from './cargoworld.mjs'
import { groomOn } from './groom.ts'
import { groomWorld } from './groomworld.mjs'
import { partFile } from './names.ts'
import { keepWork } from './keepwork.mjs'
import { laneMark } from './lanestate.mjs'
import { park, retryAlone } from './park.ts'
import { planWorld } from './planworld.mjs'
import { load, update } from './records.mjs'
import { bugsWorld } from './bugswait.mjs'
import * as queuedir from './queuedir.mjs'
import { unmet } from '../../devboard/hooks/reader/needwait.ts'
import { doneIds, partTexts } from './item.mjs'
import { added as addedFiles, titleOf } from './queuedir.ts'
import { replay } from './rebase.ts'
import { rustRoot } from './rustroot.mjs'
import { sessionIn } from './sessionworld.mjs'
import { shipWorld } from './shipworld.mjs'
import { failingOf } from './testbatch.ts'
import { testsSection } from './testrules.ts'
import { passWorld, vipWorld } from './waitsworld.mjs'
import { exited, firstLine, git, gitOk, gitOut, isDir, logLines, ownEnv, quietGit, readText, sayer, targetSweep, tool, toolLogged }
  from './world.mjs'

const CLI = fileURLToPath(new URL('./cli.mjs', import.meta.url))
const AGAIN = 120                                    // seconds before a ship whose node failed is started again

// What the feature runner, the bug, tests and Refactor runners each have of their own: the list's name, the queue
// folder and the idle mark
export const laneOf = (f) => ({
  bugs: { list: 'Bugs', idle: '.bugs-idle', folder: 'bugs' },
  testfix: { list: 'Queue', idle: '.testfix-idle', folder: 'tests' },
  refactor: { list: 'Refactor', idle: '.refactor-idle', folder: 'refactor' },
}[f.lane] ?? { list: 'Queue', idle: '.bugs-idle', folder: 'app' })

// A node's first error line in what it said on stderr
const firstError = (text) =>
  (text.split('\n').find((l) => /^[A-Za-z]*Error|^usage/.test(l)) ?? firstLine(text)).slice(0, 200)

// ship <sha> in a node of its own, beside the next build (bash's ( ship "$sha" ) &), <title> its item's title as its
// build started (a park finds the item by it): its one-line answer once it gave one (shipped, parked, stopping; a
// session's answer file when its node died in it). Node failing before: said once, started again in 2 min; a wrong
// call is not; its node gone (an nvm update): '', the runner stops and the watchdog's doctor settles the item. <how>:
// node, the part and the wait, for the tests
const HOW = { node: process.execPath, cli: CLI, again: AGAIN }   // how a ship beside runs, unless a test says
export async function shipBeside(say, sha, title, how = HOW, past = false) {
  const dir = mkdtempSync(join(tmpdir(), 'ship.'))
  const [end, errs] = [join(dir, 'answer'), join(dir, 'err')]
  try {
    for (let said = ''; ;) {
      const err = openSync(errs, 'w')               // a file, not a pipe: the loop may sleep while it runs
      const child = spawn(how.node, ['--no-warnings', how.cli, 'ship', sha, end, title],
        { stdio: ['inherit', 'inherit', err], env: past ? { ...process.env, VIP: '1' } : process.env })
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

// The SaveWorld of runner/ts/inbox.ts (the loop's fetch and main), and whether a sha is on main
export function saveWorld(f) {
  return {
    fetch: () => {
      quietGit(f.repo, 'fetch', '-q', 'origin')
    },
    onMain: (sha) => gitOk(f.repo, 'merge-base', '--is-ancestor', sha, 'origin/main'),
    mainHead: () => gitOut(f.repo, 'rev-parse', 'origin/main'),
    say: sayer(f),
  }
}

// The BuildWorld of runner/ts/buildloop.ts
export function buildWorld(f, shipHow = undefined) {
  const lane = laneOf(f)
  const pass = passWorld(f, lane.idle)               // the bug and tests runners wait for an item; the feature runner ends
  const shipping = shipWorld(f)
  const testfix = f.lane === 'testfix'               // no groom session: its items are the tests job's (the Refactor lane is groomed with the app and bugs)
  const runner = (name) => join(f.t, 'runner', name)
  const fl = lane.folder
  const seenFile = join(f.s, `queue-seen-${fl}.json`)
  let folderAdded = []
  const shipTitles = new Set()                        // the titles the loop gave to ship, till it answers: hidden from the next pick
  // The Refactor lane's two builders (builders.ts): state/builders-refactor.json holds each one's titles, its build and its
  // ships, written only under records.mjs's lock. Other lanes have one builder: they hold nothing and claim all
  const claims = join(f.s, 'builders-refactor.json')
  let building = ''                                   // the title this builder claimed last
  const mine = () => [...new Set([building, ...shipTitles].filter(Boolean))]
  const note = () => f.lane === 'refactor' && update(claims, {}, (r) => { r[f.builder] = mine() })
  const theirs = (title) => f.lane === 'refactor' && takenBy(load(claims, {}), f.builder, title)   // the other builder has it
  note()                                              // a start clears the builder's earlier claim
  const turnNow = () => {
    try {
      const key = laneBy('folder', fl)?.state ?? fl
      return Number(keyed(JSON.parse(readText(join(f.s, 'queue-turns.json'))), key)) || 0
    } catch {
      return 0
    }
  }
  return {
    ...pass,
    ...bugsWorld(f),
    ...saveWorld(f),
    ...planWorld(f),
    agyOn: () => tool('settings', f.lane, '--source').out === 'antigravity',   // the lane runs on Antigravity (its pick, the switch on, no refusal wait ahead): no usage gate
    lane: f.lane,
    dev: f.dev,
    sweep: (verb, folder) => targetSweep(f.log, verb, folder),
    list: lane.list,
    devTree: () => {
      if (!isDir(f.dev)) git(f.repo, 'worktree', 'add', '-q', '--detach', f.dev, 'origin/main')
    },
    groom: testfix ? async () => {} : (list, added) => groomOn(groomWorld(f, 'queues'), list, folderAdded.splice(0)),
    // the hand-dropped items, into the queue folder
    applyInbox: () => {
      toolLogged(f.log, 'inbox-take', fl)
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
    // the tests runner's recheck: the item's tests alone (cargo nextest) in the build folder at <sha>; the ones still failing, null when no
    // test ran (a folder with leftovers is not touched)
    recheck: (sha, tests) => {
      if (gitOut(f.dev, 'status', '--porcelain') || !gitOk(f.dev, 'checkout', '-q', '--detach', sha)) return null
      const log = join(f.t, 'sessions', `recheck-${sha.slice(0, 7)}.log`)
      mkdirSync(dirname(log), { recursive: true })
      const fd = openSync(log, 'w')
      const ran = spawnSync(CARGO, ['nextest', 'run', '--no-fail-fast', '-E', tests.map(nextestFilter).join(' | ')],
        { cwd: rustRoot(f.dev), env: ownEnv({}), stdio: ['ignore', fd, fd] })
      closeSync(fd)
      if (ran.error) appendFileSync(log, `${CARGO}: ${ran.error.message}\n`)
      return failingOf(tests, logLines(log), ran.status)
    },
    dropItem: (title, why) => {                      // the queue folder takes it out
      toolLogged(f.log, 'queuedir', 'drop', fl, title, why)
    },
    workAt: (sha) => {                               // the queue folder's items in order, minus the ones in flight
      const inFlight = sha !== gitOut(f.repo, 'rev-parse', 'origin/main')
        ? splitLines(gitOut(f.repo, 'log', '--format=%s', `origin/main..${sha}`)) : []
      const done = doneIds(queuedir.ROOT)           // a need is met when its item is in any lane's done/
      const mine = queuedir.items(fl)
      const texts = partTexts(queuedir.ROOT, mine)
      const files = mine.filter((i) => inboxItem(i.text) && unmet(i.text, done, texts).length === 0 &&
        !inFlight.some((s) => sameTitle(titleOf(i.text), s)) && ![...shipTitles].some((s) => sameTitle(titleOf(i.text), s)) &&
        !theirs(titleOf(i.text)))
      const sorted = order(files.map((i) => i.text.trim().split('\n')), turnNow(), new Date())
      return sorted.map((idx) => ({ title: titleOf(files[idx].text), text: files[idx].text.trim() }))
    },
    pull: () => {
      quietGit(f.repo, 'pull', '-q', '--ff-only')
    },
    parts: (item) => queuedir.partsOf(fl, queuedir.find(fl, item)),
    itemSpec: (item) => {
      const texts = item.split(' · ').map((t) => {
        const name = queuedir.find(fl, t)
        return queuedir.items(fl).find((i) => i.name === name)?.text.trim() ?? ''      // a pair as its text too
      }).filter(Boolean)
      return texts.length ? `${item}\n\n${texts.join('\n\n')}` : item
    },
    // the build and its ship
    prompt: () => readText(runner('prompt.md')),
    testRules: (base) => testsSection(gitOut(f.repo, 'show', `${base}:WORK.md`)),
    session: sessionIn(f, f.repo, f.stop),
    // true when this builder may build <title>: the other one does not hold it (the next workAt leaves a refused one out)
    claim: (title) => {
      if (f.lane !== 'refactor') return true
      let ok = false
      update(claims, {}, (r) => {
        ok = !takenBy(r, f.builder, title)
        if (ok) r[f.builder] = [...new Set([title, ...shipTitles])]
      })
      if (ok) building = title
      return ok
    },
    ship: (sha, given, past = false) => {
      const title = given || gitOut(f.repo, 'log', '-1', '--format=%s', sha).trim()   // the first one has no title given: its subject
      shipTitles.add(title)
      note()
      return shipBeside(pass.say, sha, title, shipHow, past).finally(() => {
        shipTitles.delete(title)
        note()
      })
    },
    lastShipped: () => laneMark(f.s, f.marks, 'shipped').trim(),
    replay: (dir, sha, onto, from) => replay(shipping, dir, sha, onto, from),
    park: (sha, why, title) => park(shipping, sha, why, title),
    retryAlone: (title, why) => retryAlone(shipping, title, why),
    partPath: (item) => {                           // where a build writes its item's new text (a part built)
      mkdirSync(join(f.s, 'items'), { recursive: true })
      const part = partFile(f.s, fl, item)
      rmSync(part, { force: true })                 // an earlier build's file must not mark this one's ship
      return part
    },
    // VIP (vip.ts): the lane's first mark while its item is queued and not being shipped; one item's mark gone
    ...vipWorld(f, () => queuedir.items(fl), (title) => [...shipTitles].some((s) => sameTitle(s, title)) || theirs(title)),
    keepWork,
    setAside: (base) => {
      git(f.dev, 'stash', '-q', '-u')
      git(f.dev, 'checkout', '-q', '--detach', base)
    },
  }
}
