// One Claude session (runner/ts/session.ts) on a made-up world: the lane's settings to claude's arguments and its
// .how, the screen rule and guard for every session, the workflows note for a build only, its result and its queue.log
// line, a session the network or a Pause cut off going on in the same session (at most 6 times; a runner's own Pause
// cuts only its own), one that ended while claude -p stopped its background task going on too, told to run it in the
// foreground (and both build prompts' step 4 saying so), one that cannot, the usage limit (and the line that says when
// it resets) and the network read from the end of its answer and its stderr, the end its caller reads with the wait
// for that limit, charter.md opening every prompt, and no wakeup or timer for any session. The bash side:
// sessionreal.test.mjs and settings.test.mjs. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { AGY_GOES_ON } from '../agy.ts'
import { SCREEN_RULE } from '../screen.ts'
import { NO_RESET } from '../limitwait.ts'
import { waitsWorld } from '../waitsworld.mjs'
import { BACKGROUND_PROMPT, backgroundStopped, creditGone, claudeArgs, mcpWithout, cutOffPrompt, endLines, fableLimited, limited, limitLine, loginEnd, NO_WAKEUPS, sessionName,
  offline, resultOf, session, settingsOf, stageOf, WORKFLOWS_NOTE } from '../session.ts'
import { asked } from './mackit.mjs'
import { tempDir } from './tempdir.mjs'

const ANSWER = '/t/sessions/20261007-104100-build.txt'
const MCP = '{"mcpServers":{"idea":{}}}'
const GUARD = '{"hooks":"the screen guard"}'
const ruled = (task) => `${task}\n\n${SCREEN_RULE}`               // a task as claude gets it

// A made-up world: <runs>, one a claude run, each the files it leaves ({ answer, err, sid }); the settings said; the
// Pause and the health check at each look
function world({ runs = [{ answer: 'READY abc1234 build\n' }], said = 'opus max off', lane = '', pauses = 'queue',
  paused = () => false, charter = '', source = 'subscription', misses = 0, quota = () => null } = {}) {
  const files = new Map()
  const w = {
    charter, lane, pauses, held: '', guard: GUARD, mcp: MCP, said: [], slept: [], calls: [], begun: [], refusals: [], skipped: [], oks: 0,
    // 'antigravity' is Antigravity's Claude pool on (a build's Argon pool off); 'both' has the two
    source: (pool) => (typeof source === 'function' ? source(pool) : source === 'both' ? 'antigravity'
      : source === 'antigravity' && pool !== 'claude' ? 'subscription' : source),
    agyNote: 'AGY NOTE',
    agyRefused: (words, until, pool) => w.refusals.push(pool !== 'claude' ? [words, until, pool] : [words, until]),
    agyQuota: quota,
    agySkipped: (pool, q) => { w.skipped.push([pool, q.percent]) },
    agyMissed: () => ++misses,
    agyOk: () => w.oks++,
    now: () => new Date(Date.UTC(2026, 9, 7, 10, 41, 0, 250)),
    settings: () => settingsOf(said),
    answerFile: (label) => ANSWER.replace('build', label),
    started: (answer) => w.begun.push(answer),
    write: (path, text) => files.set(path, text),
    read: (path) => files.get(path) ?? '',
    claude: async (answer, label, args, bin = 'claude') => {
      w.calls.push({ label, args, bin })
      const run = runs.shift() ?? {}
      files.set(answer, run.answer ?? '')
      files.set(answer + '.err', run.err ?? '')
      files.set(answer + '.sid', run.sid ?? '')
      if (run.model) files.set(answer + '.model', run.model + '\n')     // live: the model Claude Code started on
      if (run.tokens) files.set(answer + '.tokens', run.tokens + '\n')   // live: an agy session's total tokens
    },
    creditUsedUp: () => w.said.push('credit flag off'),
    commitOf: (sha) => sha,
    usage: (sids) => `$0.42 of [${sids}]`,
    stopped: () => '',
    paused,
    came: () => false,
    red: () => null,
    macs: [],                                        // the ticket sessions that wait for the Mac at each look (mackit.mjs)
    macWaits: () => asked(w.macs),
    say: (line) => w.said.push(line),
    sleep: (s) => w.slept.push(s),
    files,
  }
  return w
}

test("a session runs on its lane's settings and says its result, its cost and what it ran on", async () => {
  const w = world({ lane: 'tools', pauses: 'tools' })
  const end = await session(w, 'Do the task.', 'build')
  assert.deepEqual(w.calls[0].args, ['-p', ruled('Do the task.'), '--name', 'pr-watch-tools', '--model', 'opus', '--permission-mode', 'auto',
    '--effort', 'max', '--output-format', 'stream-json', '--verbose', '--disallowedTools', NO_WAKEUPS, '--settings', GUARD, '--strict-mcp-config', '--mcp-config', MCP])
  assert.equal(w.files.get(ANSWER + '.how'), 'build · opus · max · workflows off\ntools\ntools\n')   // its Pause's name last
  assert.deepEqual(w.begun, [ANSWER])
  assert.deepEqual(w.said, ['  build session: READY abc1234 build · $0.42 of [] · opus · max · workflows off'])
  assert.deepEqual(end, { result: 'READY abc1234 build', answer: ANSWER, limited: false, offline: false, login: false, credit: false,
    limitWait: NO_RESET, fableLimit: false, model: 'opus', stopped: false })
})

test('"default" passes no --model and no --effort; the feature runner is "runner" in its .how, its Pause "queue"', async () => {
  const w = world({ said: 'default default off' })
  await session(w, 'Do it.', 'fix')
  assert.deepEqual(w.calls[0].args, ['-p', ruled('Do it.'), '--name', 'pr-watch-build', '--permission-mode', 'auto', '--output-format', 'stream-json',
    '--verbose', '--disallowedTools', NO_WAKEUPS, '--settings', GUARD, '--strict-mcp-config', '--mcp-config', MCP])
  assert.equal(w.files.get(ANSWER.replace('build', 'fix') + '.how'), 'build · default · default · workflows off\nrunner\nqueue\n')
  assert.deepEqual(settingsOf(''), { model: '', effort: '', flows: '' })
  assert.deepEqual(claudeArgs('x', 's1', { model: '', effort: 'low', flows: '' }, GUARD).slice(0, 4), ['-p', 'x', '--resume', 's1'])
})

test('every session starts strict with the user\'s servers but the SonarQube one', () => {
  const said = JSON.parse(mcpWithout({ idea: { a: 1 }, sonarqube: { b: 2 } }))
  assert.deepEqual(said, { mcpServers: { idea: { a: 1 } } })
  assert.equal(mcpWithout(undefined), '{"mcpServers":{}}')
  const args = claudeArgs('x', '', { model: '', effort: '', flows: '' }, GUARD, '', mcpWithout({ sonarqube: {} }))
  assert.ok(args.includes('--strict-mcp-config') && !args.join(' ').includes('sonar'))
})

test('each session is named by its job: build, bugfix, tools, docs, triage, doctor; one cut off keeps its name', async () => {
  // the maintainer, 2026-10-15: "I want normal, descriptive names/suffixes" (over pr-watch-ef and pr-watch-e0)
  const named = [['', 'build'], ['', 'fix'], ['', 'rebase'], ['', 'groom'], ['bugs', 'build'], ['bugs', 'fix'], ['tools', 'build'],
    ['tools', 'fix'], ['', 'docsweep'], ['', 'triage'], ['', 'doctor'], ['bugs', 'doctor']].map(([lane, label]) => sessionName(lane, label))
  assert.deepEqual(named, ['pr-watch-build', 'pr-watch-build', 'pr-watch-build', 'pr-watch-build', 'pr-watch-bugfix', 'pr-watch-bugfix',
    'pr-watch-tools', 'pr-watch-tools', 'pr-watch-docs', 'pr-watch-triage', 'pr-watch-doctor', 'pr-watch-doctor'])
  const cut = world({ lane: 'bugs', runs: [{ err: 'API Error: ECONNRESET\n', sid: 's1' }, { answer: 'READY abc bug\n' }] })
  await session(cut, 'Fix it.', 'fix')
  assert.deepEqual(cut.calls.map((c) => c.args.slice(c.args.indexOf('--name'), c.args.indexOf('--name') + 2)),
    [['--name', 'pr-watch-bugfix'], ['--name', 'pr-watch-bugfix']])
})

test('workflows on: a build gets the note after its prompt, no other session does', async () => {
  const build = world({ said: 'default default on' })
  await session(build, 'Build it.', 'build')
  assert.equal(build.calls[0].args[1], `${ruled('Build it.')}\n\n${WORKFLOWS_NOTE}`)
  assert.match(build.said[0], / · default · default · workflows on$/)
  const fix = world({ said: 'default default on' })
  await session(fix, 'Fix it.', 'fix')
  assert.equal(fix.calls[0].args[1], ruled('Fix it.'))
})

test('every session gets the screen rule after its task and the screen guard; one cut off keeps the guard', async () => {
  for (const label of ['build', 'fix', 'rebase', 'triage', 'doctor', 'groom']) {
    const w = world()
    await session(w, `The ${label} task.`, label)
    assert.equal(w.calls[0].args[1], ruled(`The ${label} task.`), label)
    assert.deepEqual(w.calls[0].args.slice(-5, -3), ['--settings', GUARD], label)
  }
  const cut = world({ runs: [{ err: 'API Error: ECONNRESET\n', sid: 's1' }, { answer: 'READY abc build\n' }] })
  await session(cut, 'Do it.', 'build')
  assert.deepEqual(cut.calls[1].args.slice(-5, -3), ['--settings', GUARD])   // its rule: in the session it goes on in
})

// 2026-10-10: a build called ScheduleWakeup (1200 s) for its reviewer, said READY, and claude -p stayed up 17 min more
// for the wakeup, so no session may set one
test('no session may schedule a wakeup or a timer: not its first run, not one that goes on with --resume', async () => {
  const w = world({ runs: [{ err: 'API Error: ECONNRESET\n', sid: 's1' }, { answer: 'READY abc build\n' }] })
  await session(w, 'Do it.', 'build')
  assert.deepEqual(w.calls.map((run) => run.args.slice(2, 4)), [['--name', 'pr-watch-build'], ['--resume', 's1']])
  for (const run of w.calls) {
    assert.equal(run.args[run.args.indexOf('--disallowedTools') + 1], 'ScheduleWakeup,CronCreate,CronDelete')
  }
})

test('cut off by the network: it goes on in the same session after a minute, told so, and its result counts', async () => {
  const w = world({ runs: [{ answer: '', err: 'API Error: ECONNRESET\n', sid: 's1\n' }, { answer: 'READY abc build\n' }] })
  const end = await session(w, 'Do the task.', 'build')
  assert.equal(w.calls.length, 2)
  assert.deepEqual(w.calls[1].args.slice(0, 4), ['-p', cutOffPrompt(false), '--resume', 's1'])
  assert.match(cutOffPrompt(false), /^You were cut off mid-work \(the network or Claude's servers dropped\); it is back now\./)
  assert.deepEqual(w.slept, [60])
  assert.equal(w.said[0], '  build session cut off (the network or the API): it goes on in the same session when it is green')
  assert.equal(end.result, 'READY abc build')
})

test('cut off by a Pause: it waits for Resume, then goes on at once, told the maintainer paused it', async () => {
  const looks = [false, true, true]                                  // free at the start; paused at the cut and at the
  const paused = () => looks.shift() ?? false                        // next look; then Resume
  const w = world({ runs: [{ answer: '', sid: 's9' }, { answer: 'WAITING for the maintainer\n' }], paused })
  const end = await session(w, 'Do it.', 'build')
  assert.deepEqual(w.calls[1].args.slice(0, 4), ['-p', cutOffPrompt(true), '--resume', 's9'])
  assert.match(cutOffPrompt(true), /\(the maintainer paused the runners\)/)
  assert.deepEqual(w.said.slice(0, 3), ['  build session cut off (paused by you): it goes on in the same session when it is green',
    'paused by you: no Claude session starts until Resume', 'resumed: nothing paused, the health check is green'])
  assert.deepEqual(w.slept, [30])                                   // ready's look, no minute after a Pause
  assert.equal(end.result, 'WAITING for the maintainer')
})

test("pause bugs cuts only the bug runner's session, the build runner's goes on; resume bugs goes on in the same session id",
  async (it) => {
    const s = tempDir(it, 'lanepause')
    const own = waitsWorld({ s, pauses: 'bugs' }).paused   // the files the runners read: state/PAUSED-<lane>
    const build = waitsWorld({ s, pauses: 'queue' }).paused
    const w = world({ lane: 'bugs', pauses: 'bugs', paused: own, runs: [{ answer: '', sid: 's9' }, { answer: 'READY abc1234 bug\n' }] })
    const run = w.claude
    let buildHeld = null
    w.claude = (answer, label, args) => {
      if (!w.calls.length) {                        // pause bugs while its session runs
        writeFileSync(join(s, 'PAUSED-bugs'), '2026-10-09T21:04:00\n')
        buildHeld = build()
      }
      return run(answer, label, args)
    }
    w.sleep = (secs) => {                           // resume bugs at ready's first look
      w.slept.push(secs)
      rmSync(join(s, 'PAUSED-bugs'))
    }
    const end = await session(w, 'Do it.', 'build')
    assert.equal(buildHeld, false)
    assert.deepEqual(w.calls[1].args.slice(0, 4), ['-p', cutOffPrompt(true), '--resume', 's9'])
    assert.equal(w.said[0], '  build session cut off (paused by you): it goes on in the same session when it is green')
    assert.equal(end.result, 'READY abc1234 bug')
  })

test('at most 6 times on; no session id, or not cut off by the network or a Pause: it ends with no result', async () => {
  const cut = { answer: 'Error: overloaded\n', sid: 's1' }
  const w = world({ runs: Array(9).fill(cut) })
  const end = await session(w, 'x', 'build')
  assert.equal(w.calls.length, 7)
  assert.deepEqual(end, { result: '', answer: ANSWER, limited: false, offline: true, login: false, credit: false, limitWait: NO_RESET, fableLimit: false, model: 'opus', stopped: false })
  assert.match(w.said.at(-1), new RegExp(`^  build session: no result line \\(see ${ANSWER}\\) · `))
  const noSid = world({ runs: [{ err: 'getaddrinfo ENOTFOUND api.anthropic.com' }] })
  await session(noSid, 'x', 'build')
  assert.equal(noSid.calls.length, 1)
  const quiet = world({ runs: [{ answer: 'I stopped.\n', sid: 's1' }] })
  await session(quiet, 'x', 'build')
  assert.equal(quiet.calls.length, 1)
})

test("a Fable stage never starts on Antigravity", async () => {
  const w = world({ source: 'antigravity', said: 'fable high off', runs: [{ answer: 'READY abc1234 build\n' }] })
  await session(w, 'Do the task.', 'build')
  assert.equal(w.calls.length, 1)
  assert.equal(w.calls[0].bin, 'claude')
  assert.deepEqual(JSON.parse(w.files.get(ANSWER + '.source')), { source: 'claude', model: 'fable', effort: 'high', out_till: 0 })
  assert.match(w.said[0], /fable · high · workflows off$/)
})

test("the Fable limit is a limit, and Fable's", () => {
  const fable = "You've reached your Fable limit\n"
  assert.equal(limited('', fable), true)
  assert.equal(fableLimited('', fable), true)
  assert.equal(limited('', "You've hit your session limit · resets 3pm\n"), true)
  assert.equal(fableLimited('', "You've hit your session limit · resets 3pm\n"), false)
})

test('the usage limit: the last 5 lines of its answer or its stderr, any case', () => {
  assert.equal(limited("Claude AI usage limit reached|1759845600\n", ''), true)
  assert.equal(limited('', "You've hit your weekly limit · resets Oct 9\n"), true)
  assert.equal(limited('', 'API Error: Rate limit\n'), true)
  assert.equal(limited('usage limit\n1\n2\n3\n4\n5\n', ''), false)  // too far up
  assert.equal(limited('READY abc build\n', 'nothing\n'), false)
})

test("the limit's line: the one that says when it resets, else the first; '' when none", () => {
  const resets = "You've hit your session limit · resets 3pm (Europe/Athens)"
  assert.equal(limitLine('API Error: Rate limit\n', `${resets}\n`), resets)
  assert.equal(limitLine('API Error: Rate limit\nusage limit\n', ''), 'API Error: Rate limit')
  assert.equal(limitLine(`${resets}\n1\n2\n3\n4\n5\n`, ''), '')   // too far up
})

test('a session the usage limit stopped ends with the wait until it resets', async () => {
  const w = world({ runs: [{ answer: "You've hit your session limit · resets 3pm (Europe/Athens)\n" }] })
  const end = await session(w, 'x', 'build')                        // at 13:41 in Athens
  assert.equal(end.limited, true)
  assert.deepEqual(end.limitWait, { seconds: 80 * 60, again: 'again at 15:01 (the limit resets 15:00)' })
})

test('the network: the last 3 lines of its answer or its stderr, any case', () => {
  assert.equal(offline('', "API Error: Can't reach the API\n"), true)
  for (const said of ['ENOTFOUND', 'ECONNRESET', 'ETIMEDOUT', 'Overloaded', 'a network error']) {
    assert.equal(offline(said, ''), true, said)
  }
  assert.equal(offline('ECONNRESET\n1\n2\n3\n', ''), false)        // too far up
  assert.equal(offline('READY abc build', ''), false)
})

test("a login that expired is the login down: claude -p's own words (2026-10-15 02:35), not the network", () => {
  // the build lane stopped and a tools build parked on this line, though the login came back at 02:47
  assert.equal(loginEnd('Failed to authenticate: OAuth session expired and could not be refreshed\n', ''), true)
  assert.equal(loginEnd('', 'Failed to authenticate: API Error: 401\n'), true)
  assert.equal(offline('Failed to authenticate: API Error: 401\n', ''), false)
})

test('a login lost partway (2026-10-22 17:32) is the login down: access disabled, "run /login", invalid key, OAuth token', () => {
  for (const said of ['Your organization has disabled Claude subscription access for Claude Code · Use an Anthropic API key instead',
    'Please run /login', 'Invalid API key', 'Not logged in · Please run /login', 'OAuth token has expired']) {
    assert.equal(loginEnd(said, ''), true, said)
    assert.equal(loginEnd('', said + '\n'), true, said)
  }
  assert.equal(loginEnd('Invalid API key\n1\n2\n3\n', ''), false)  // too far up
  assert.equal(loginEnd('READY abc build', ''), false)
})

test('a session that ends on the login: not resumed, not a failure, state/login-failed written; a result line wins', async () => {
  const said = 'Your organization has disabled Claude subscription access for Claude Code\n'
  const w = world({ runs: [{ answer: said, sid: 's1' }, { answer: 'READY abc1234 build\n' }] })
  const wrote = []
  w.login = { read: () => wrote.at(-1) ?? '', write: (t) => wrote.push(t), clear: () => {}, seconds: () => 1000, clock: () => '17:32',
    probe: () => false, say: (line) => w.said.push(line) }
  const end = await session(w, 'x', 'build')
  assert.equal(w.calls.length, 1)                                   // no go on, though it has a session id
  assert.deepEqual([end.result, end.login, end.offline, end.limited], ['', true, false, false])
  assert.deepEqual(wrote, ['17:32\n1000\n'])
  assert.match(endLines(end), /\nlogin\n$/)
  const done = world({ runs: [{ answer: 'Invalid API key\nREADY abc1234 build\n' }] })
  assert.equal((await session(done, 'x', 'build')).login, false)
})

test('its result is the last READY, WAITING, FAILED or PARKED line; its end, line by line, for its caller', () => {
  assert.equal(resultOf('READY a build\nnotes\nFAILED build · tests fail\nREADYish\n'), 'FAILED build · tests fail')
  assert.equal(resultOf('PARKED the look is not settled'), 'PARKED the look is not settled')
  assert.equal(resultOf('All done.\n'), '')
  assert.equal(resultOf('notes\n`READY abc1234 build`\n'), 'READY abc1234 build')   // in backticks or bold, still the result
  assert.equal(resultOf('**PARKED the look is not settled**'), 'PARKED the look is not settled')
  assert.equal(endLines({ result: 'READY a b', answer: '/a.txt', limited: false, offline: false }), '/a.txt\nREADY a b\n\n')
  assert.equal(endLines({ result: '', answer: '/a.txt', limited: true, offline: true }), '/a.txt\n\nlimited offline\n')
})

test('each runner prompt starts with charter.md, then its task and the screen rule; one cut off is not told it again', async () => {
  for (const label of ['build', 'doctor', 'triage', 'fix']) {
    const w = world({ charter: '# Who does what\n\nFixing is ours.\n' })
    await session(w, 'Do the task.', label)
    assert.equal(w.calls[0].args[1], `# Who does what\n\nFixing is ours.\n\n${ruled('Do the task.')}`)
  }
  const cut = world({ charter: '# Who', runs: [{ err: 'ECONNRESET\n', sid: 's1\n' }, { answer: 'READY x\n' }] })
  await session(cut, 'Do the task.', 'build')
  assert.equal(cut.calls[1].args[1], cutOffPrompt(false))
})

// claude -p's words as it stopped a build's review agent (2026-10-09), and an older release's
const BG_STOPPED = 'Background tasks still running 10m after the last turn (subagent "Review part 5 diff"); stopping ' +
  'them. Set CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS=0 to wait indefinitely.\n'
const BG_TERMINATED = 'Background tasks still running after 600s; terminating. Set ' +
  'CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS=0 to wait indefinitely.\n'

test('ended while claude -p stopped its background task: it goes on at once in the same session, told to run it in ' +
  'the foreground', async () => {
  const w = world({ runs: [{ answer: "The reviewer is still running; I'll act on its findings when it reports.\n",
    err: BG_STOPPED, sid: 's7\n' }, { answer: 'READY abc build\n' }] })
  const end = await session(w, 'Do the task.', 'build')
  assert.equal(w.calls.length, 2)
  assert.deepEqual(w.calls[1].args.slice(0, 4), ['-p', BACKGROUND_PROMPT, '--resume', 's7'])
  assert.match(BACKGROUND_PROMPT, /Run it again, in the foreground \(run_in_background false\)/)
  assert.deepEqual(w.slept, [])                                     // no minute: nothing dropped
  assert.equal(w.said[0], '  build session ended while its background task ran (claude -p stopped it): it goes on ' +
    'in the same session when it is green')
  assert.equal(end.result, 'READY abc build')
})

test("a background task stopped is read from the last 3 lines of its stderr, in claude's words then and now", () => {
  assert.equal(backgroundStopped(BG_STOPPED), true)
  assert.equal(backgroundStopped(BG_TERMINATED), true)
  assert.equal(backgroundStopped(`${BG_STOPPED}1\n2\n3\n`), false)  // too far up
  assert.equal(backgroundStopped('Background tasks: 1 running\n'), false)
})

test('a result line wins over a background task stopped after it; a network word does not hide the stop', async () => {
  const done = world({ runs: [{ answer: 'READY abc build\n', err: BG_STOPPED, sid: 's7' }] })
  assert.equal((await session(done, 'x', 'build')).result, 'READY abc build')
  assert.equal(done.calls.length, 1)
  const both = world({ runs: [{ answer: 'Waiting on the network check.\n', err: BG_STOPPED, sid: 's7' },
    { answer: 'READY abc build\n' }] })
  await session(both, 'x', 'build')
  assert.equal(both.calls[1].args[1], BACKGROUND_PROMPT)
  assert.deepEqual(both.slept, [])
})

test("both build prompts' step 4 start the review agent in the foreground", () => {
  for (const name of ['prompt.md', 'prompt-tools.md']) {
    const text = readFileSync(new URL(`../../${name}`, import.meta.url), 'utf8')
    const step4 = text.slice(text.indexOf('\n4. Review:'), text.indexOf('\n5. '))
    assert.match(step4.replace(/\s+/g, ' '), /Start it with run_in_background false and wait for its answer/, name)
    assert.match(step4.replace(/\s+/g, ' '), /^\s*4\. Review: an S item skips this step/, name)   // 2026-10-13
    assert.match(step4.replace(/\s+/g, ' '), /Agent tool with `model: "opus"` and `effort: "high"` in the call/, name)   // 2026-10-15
  }
})

test('the stage of a label picks the settings: each job its own key, plan the plan line, the rest the build line; the size goes with it', async () => {
  assert.deepEqual(['plan', 'doctor', 'triage', 'groom', 'build', 'fix', 'rebase', 'docsweep'].map(stageOf),
    ['plan', 'doctor', 'triage', 'groom', 'build', 'build', 'build', 'docsweep'])
  const w = world()
  const asked = []
  w.settings = (stage, size) => (asked.push([stage, size]), settingsOf('sonnet high off'))
  await session(w, 'Plan it.', 'plan', { size: 'M' })
  await session(w, 'Fix it.', 'fix')
  assert.deepEqual(asked, [['plan', 'M'], ['build', '']])
  assert.equal(w.files.get(ANSWER.replace('build', 'plan') + '.how'), 'plan · sonnet · high · workflows off\nrunner\nqueue\n')
  assert.match(w.said[0], /^  plan session: READY abc1234 build · .* · sonnet · high · workflows off$/)   // its label is its stage
})

test('a retry always runs on Opus, high, whatever the lane says; its stage is in its .how and its queue.log line', async () => {
  const w = world({ said: 'sonnet medium on' })
  w.settings = () => assert.fail('a retry does not ask for the lane\'s settings')
  const end = await session(w, 'Build it again.', 'build', { retry: true, size: 'M' })
  assert.deepEqual(w.calls[0].args.slice(4, 6), ['--model', 'opus'])
  assert.equal(w.calls[0].args[w.calls[0].args.indexOf('--effort') + 1], 'high')
  assert.equal(w.files.get(ANSWER + '.how'), 'retry · opus · high · workflows off\nrunner\nqueue\n')
  assert.match(w.said[0], /^  build session: READY abc1234 build · .* · retry · opus · high · workflows off$/)
  assert.equal(w.calls[0].args[1].includes('WORKFLOWS ON'), false)         // a retry reviews as the prompt says
  assert.equal(end.model, 'opus')
})

test('the sessions an item took on besides this one are named in the .how, for what the item cost: plans on the fourth line, failed builds on the fifth', async () => {
  const w = world()
  await session(w, 'Build it.', 'build', { plans: ['a-plan.txt', 'c-plan.txt'], before: ['b-build.txt'] })
  assert.equal(w.files.get(ANSWER + '.how'), 'build · opus · max · workflows off\nrunner\nqueue\na-plan.txt c-plan.txt\nb-build.txt\n')
  const none = world()
  await session(none, 'Build it.', 'build', { plans: [], before: [] })
  assert.equal(none.files.get(ANSWER + '.how'), 'build · opus · max · workflows off\nrunner\nqueue\n')
})

test('the model a session ran on: the lane\'s; on "default" the one Claude Code said it started on, else none', async () => {
  const lane = world({ said: 'sonnet high off', runs: [{ model: 'claude-opus-5-5' }] })
  assert.equal((await session(lane, 'x', 'build')).model, 'sonnet')                 // the lane's wins
  const default_ = world({ said: 'default high off', runs: [{ model: 'claude-opus-5-5' }] })
  assert.equal((await session(default_, 'x', 'build')).model, 'claude-opus-5-5')    // an Opus default: no retry on Opus
  const unknown = world({ said: 'default high off' })
  assert.equal((await session(unknown, 'x', 'build')).model, '')
})

test('cut off by a Pause, then its STOP comes while it waits: not started again, said so in its end', async () => {
  const looks = [false, true, true]
  const w = world({ runs: [{ answer: '', sid: 's9' }], paused: () => looks.shift() ?? true })
  w.came = (file) => file === '/s/STOP' && w.slept.length > 0       // pressed while it waits for Resume
  const end = await session(w, 'Do it.', 'build', { ends: '/s/STOP' })
  assert.deepEqual([end.stopped, end.result, w.calls.length], [true, '', 1])
  assert.deepEqual(w.slept, [30])
})

test('a STOP already there does not hold back a session that starts at once', async () => {
  const w = world()
  w.came = (file) => file !== ''
  const end = await session(w, 'Do it.', 'fix', { ends: '/s/STOP' })
  assert.deepEqual([end.stopped, end.result, w.calls.length], [false, 'READY abc1234 build', 1])
})

test('the API credit running out: the flag off once, the same session goes on at once, no cut counted', async () => {
  const w = world({ runs: [{ answer: 'Credit balance is too low\n', sid: 'sid-1\n' }, { answer: 'READY abc1234 build\n' }] })
  const end = await session(w, 'do it', 'build')
  assert.equal(end.result, 'READY abc1234 build')
  assert.equal(w.calls.length, 2)
  assert.equal(w.calls[1].args[w.calls[1].args.indexOf('--resume') + 1], 'sid-1')
  assert.equal(w.said.filter((l) => l === 'credit flag off').length, 1)
  assert.deepEqual(w.slept, [])
})

test('the API credit running out with no session id: the item is built afresh, once only', async () => {
  const w = world({ runs: [{ answer: '', err: 'Your credit balance is too low to access the Anthropic API.\n' },
    { answer: 'Credit balance is too low\n' }] })
  const end = await session(w, 'do it', 'build')
  assert.equal(w.calls.length, 2)
  assert.ok(!w.calls[1].args.includes('--resume'))
  assert.equal(end.credit, true)                     // still refused on the subscription: not a third go
  assert.equal(w.said.filter((l) => l === 'credit flag off').length, 1)
})

test('credit words are read; a usage limit or a network error is not a credit end', () => {
  assert.ok(creditGone('Credit balance is too low', ''))
  assert.ok(creditGone('', 'error: billing_error'))
  assert.ok(!creditGone('You hit your usage limit', 'ENOTFOUND'))
  assert.match(endLines({ answer: 'a', result: '', limited: false, offline: false, credit: true }), /credit/)
})

test("a READY sha that is no commit is a failed answer; one whose start is HEAD's is HEAD, said", async () => {
  const bad = world({ runs: [{ answer: 'READY a79d72d2e5f3aaaa item title\n' }] })
  bad.commitOf = () => ''
  assert.equal((await session(bad, 'Do it.', 'build')).result, 'FAILED build · the READY sha a79d72d2e5f3aaaa is not a commit')
  const head = world({ runs: [{ answer: 'READY a79d72d2e5f3aaaa item title\n' }] })
  head.commitOf = () => 'a79d72d2effd0000'
  assert.equal((await session(head, 'Do it.', 'build')).result, 'READY a79d72d2effd0000 item title')
  assert.match(head.said[0], /not a commit, its folder's HEAD a79d72d2effd0000 starts the same/)
  const none = world({ runs: [{ answer: 'READY - doctor · nothing\n' }] })
  none.commitOf = () => ''
  assert.equal((await session(none, 'Do it.', 'doctor')).result, 'READY - doctor · nothing')
})

test('a READY word or path (plan, groom, triage) is not checked as a sha', async () => {
  for (const [answer, label] of [['READY groom', 'groom'], ['READY triage', 'triage'], ['READY /a/path/plan.md', 'plan']]) {
    const w = world({ runs: [{ answer: answer + '\n' }] })
    w.commitOf = () => ''
    assert.equal((await session(w, 'Do it.', label)).result, answer)
  }
})

// Antigravity (runner/ts/agy.ts): its runs start agy, a refusal or a silent end goes on at once as Claude
const QUOTA = 'error: Individual quota reached. Resets in 2h49m28s.\nAGY_ERROR: {"short_error":"RESOURCE_EXHAUSTED (code 429): Individual quota reached. Resets in 2h49m28s."}\n'
const NOW_S = Math.round(Date.UTC(2026, 9, 7, 10, 41, 0, 250) / 1000)

test('a session on Antigravity starts agy with its prompt and the agy note, a result tells it answered', async () => {
  const w = world({ source: 'antigravity', runs: [{ answer: 'READY abc1234 build\n', sid: 'conv-1\n', tokens: 8562 }] })
  await session(w, 'Do the task.', 'build')
  assert.equal(w.calls[0].bin, 'agy')
  assert.equal(w.calls[0].args[1], `${ruled('Do the task.')}\n\nAGY NOTE`)
  assert.ok(!w.calls[0].args.includes('--settings'))
  assert.equal(w.oks, 1)
  assert.deepEqual(w.said, ['  build session: READY abc1234 build · Antigravity 8.6k tokens · opus · max · workflows off'])
  const claude = world()
  await session(claude, 'Do the task.', 'build')
  assert.deepEqual([claude.calls[0].bin, claude.calls[0].args[1]], ['claude', ruled('Do the task.')])   // no agy note, no ok
  assert.equal(claude.oks, 0)
})

test('Antigravity refused: the wait is written once, the task goes on at once as Claude, no cut, no sleep', async () => {
  const w = world({ source: 'antigravity', runs: [{ answer: '', err: QUOTA, sid: 'conv-1\n' }, { answer: 'READY abc1234 build\n', sid: 's2\n' }] })
  const end = await session(w, 'Do the task.', 'build')
  assert.equal(end.result, 'READY abc1234 build')
  assert.deepEqual(w.calls.map((c) => c.bin), ['agy', 'claude'])             // agy is not tried again in this session
  assert.ok(!w.calls[1].args.includes('--resume'))
  assert.equal(w.calls[1].args[1], `${AGY_GOES_ON}\n\n${ruled('Do the task.')}`)
  assert.equal(w.refusals.length, 1)
  assert.equal(w.refusals[0][1], NOW_S + 2 * 3600 + 49 * 60 + 28)
  assert.match(w.refusals[0][0], /^AGY_ERROR: .*Resets in 2h49m28s/)
  assert.deepEqual(w.slept, [])
  assert.equal(w.oks, 0)
})

test('each run writes where it runs: Antigravity with its model and effort; the Claude run after a refusal its out-till', async () => {
  const written = []
  const w = world({ source: 'antigravity', said: 'opus max off', runs: [{ answer: '', err: QUOTA, sid: 'conv-1\n' }, { answer: 'READY abc1234 build\n', sid: 's2\n' }] })
  const put = w.write
  w.write = (path, text) => { if (path.endsWith('.source')) written.push(JSON.parse(text)); put(path, text) }
  await session(w, 'Do the task.', 'build')
  assert.deepEqual(written, [{ source: 'antigravity', model: 'claude-opus-5-5', effort: 'high', out_till: 0 },   // max: agy has none above high
    { source: 'claude', model: 'opus', effort: 'max', out_till: NOW_S + 2 * 3600 + 49 * 60 + 28 }])
  const groom = world({ source: 'antigravity', said: 'opus medium off', runs: [{ answer: 'READY groom\n' }] })
  await session(groom, 'Do it.', 'groom')
  assert.deepEqual(JSON.parse(groom.files.get(ANSWER.replace('build', 'groom') + '.source')),
    { source: 'antigravity', model: 'claude-opus-5-5', effort: 'medium', out_till: 0 })
  const plain = world({ said: 'default default off' })                      // "default": Claude Code's own, the board reads it from live
  await session(plain, 'Do it.', 'fix')
  assert.deepEqual(JSON.parse(plain.files.get(ANSWER.replace('build', 'fix') + '.source')), { source: 'claude', model: '', effort: '', out_till: 0 })
})

test('Antigravity ending with no result and no refusal goes on as Claude at once, with no wait written', async () => {
  const w = world({ source: 'antigravity', runs: [{ answer: 'I did some work\n', sid: 'conv-1\n' }, { answer: 'READY abc1234 build\n' }] })
  const end = await session(w, 'Do the task.', 'build')
  assert.deepEqual([end.result, w.calls.map((c) => c.bin), w.refusals, w.slept], ['READY abc1234 build', ['agy', 'claude'], [], []])
  const none = world({ source: 'antigravity', runs: [{ answer: '' }, { answer: 'READY abc1234 build\n' }] })   // no conversation either
  await session(none, 'Do the task.', 'build')
  assert.deepEqual(none.calls.map((c) => c.bin), ['agy', 'claude'])
})

test('two Antigravity ends with no result in a row count as a refusal: five hours of rest', async () => {
  const w = world({ source: 'antigravity', misses: 1, runs: [{ answer: 'half\n' }, { answer: 'READY abc1234 build\n' }] })
  await session(w, 'Do the task.', 'build')
  assert.deepEqual(w.refusals, [['two sessions in a row ended with no result', NOW_S + 5 * 3600]])
})

test('a Pause or a dropped network cuts an Antigravity session: it goes on in the same conversation', async () => {
  const looks = [false, true, false]
  const w = world({ source: 'antigravity', runs: [{ answer: '', sid: 'conv-1\n' }, { answer: 'READY abc1234 build\n' }],
    paused: () => looks.shift() ?? false })
  await session(w, 'Do it.', 'build')
  assert.deepEqual(w.calls.map((c) => c.bin), ['agy', 'agy'])
  assert.equal(w.calls[1].args[w.calls[1].args.indexOf('--conversation') + 1], 'conv-1')
  assert.equal(w.calls[1].args[1], cutOffPrompt(true))                         // the conversation has the note already
  const net = world({ source: 'antigravity', runs: [{ answer: '', err: 'getaddrinfo ENOTFOUND x\n', sid: 'c2\n' }, { answer: 'READY abc1234 build\n' }] })
  await session(net, 'Do it.', 'build')
  assert.deepEqual([net.calls.map((c) => c.bin), net.refusals, net.slept], [['agy', 'agy'], [], [60]])
})

test("Claude's own end words are not read from an Antigravity run: its credit or login words go on as Claude", async () => {
  const w = world({ source: 'antigravity', runs: [{ answer: 'Credit balance is too low\n', sid: 'c\n' }, { answer: 'READY abc1234 build\n' }] })
  await session(w, 'Do it.', 'build')
  assert.deepEqual(w.said.filter((l) => l === 'credit flag off'), [])
  assert.deepEqual(w.calls.map((c) => c.bin), ['agy', 'claude'])
})

test('a groom on Antigravity starts agy with the Claude model, as a build does', async () => {
  const groom = world({ source: 'antigravity', said: 'opus medium off', runs: [{ answer: 'READY groom\n', tokens: 100 }] })
  await session(groom, 'Groom.', 'groom')
  assert.deepEqual([groom.calls[0].bin, groom.calls[0].args.at(-1)], ['agy', 'claude-opus-5-5-medium'])
})

const bins = (w) => w.calls.map((c) => `${c.bin}:${c.args.at(-1)}`)
const argonRun = (w, i) => w.calls[i].args.at(-1)

test('a build and a fix go agy Claude, then agy Argon, then Claude Code; each step is one refusal on', async () => {
  for (const label of ['build', 'fix']) {
    const w = world({ source: 'both', said: 'opus medium off', runs: [{ answer: '', err: QUOTA }, { answer: '', err: QUOTA }, { answer: 'READY x\n' }] })
    await session(w, 'Do it.', label)
    assert.deepEqual(bins(w).map((b) => b.split(':')[0]), ['agy', 'agy', 'claude'], label)
    assert.deepEqual([argonRun(w, 0), argonRun(w, 1)], ['claude-opus-5-5-medium', 'gemini-4-argon-medium'])
    assert.equal(w.calls[1].args[1].startsWith(AGY_GOES_ON), true)
    assert.deepEqual(w.refusals.map((r) => r[2] ?? 'claude'), ['claude', 'gemini'])   // each pool rests on its own
  }
})

test('Argon answers when the Claude pool refused: the session line names it, the Claude Code run does not happen', async () => {
  const w = world({ source: 'both', runs: [{ answer: '', err: QUOTA }, { answer: 'READY abc1234 build\n', tokens: 5 }] })
  await session(w, 'Do it.', 'build')
  assert.deepEqual(w.calls.map((c) => c.bin), ['agy', 'agy'])
  assert.equal(w.oks, 1)
  assert.match(w.said.at(-1), /gemini-4-argon-high · max · workflows off$/)
})

test('a resting Claude pool is passed over: a build starts on Argon; a plan never uses Argon', async () => {
  const w = world({ source: (pool) => (pool === 'gemini' ? 'antigravity' : 'subscription'), runs: [{ answer: 'READY x\n', tokens: 1 }] })
  await session(w, 'Do it.', 'build')
  assert.equal(argonRun(w, 0), 'gemini-4-argon-high')
  const plan = world({ source: 'both', runs: [{ answer: '', err: QUOTA }, { answer: 'READY x\n' }] })
  await session(plan, 'Plan.', 'plan')
  assert.deepEqual(plan.calls.map((c) => c.bin), ['agy', 'claude'])
})

test('a docs sweep or triage whose setting is a Gemini model runs it on the Gemini pool alone, at its effort (nothing above high)', async () => {
  const geminiOnly = (pool) => (pool === 'flash' ? 'antigravity' : 'subscription')   // Flash's own pool; Argon off
  for (const [label, effort, id] of [['docsweep', 'medium', 'medium'], ['triage', 'max', 'high']]) {
    const w = world({ source: geminiOnly, said: `gemini-3.8-flash ${effort} off`, runs: [{ answer: 'READY x\n', tokens: 7 }] })
    await session(w, 'Sweep.', label)
    assert.deepEqual([w.calls.length, w.calls[0].bin, argonRun(w, 0)], [1, 'agy', `gemini-3.8-flash-${id}`], label)
    assert.match(w.said.at(-1), new RegExp(`gemini-3\\.8-flash-${id} · ${effort} · workflows off$`))
    assert.deepEqual(JSON.parse(w.files.get(ANSWER.replace('build', label) + '.source')),
      { source: 'antigravity', model: 'gemini-3.8-flash', effort: id, out_till: 0 })
  }
})

test('Argon nearly spent does not skip Flash: the quota asked for a Gemini model setting is that model\'s (2026-11-08)', async () => {
  const quota = (pool) => ({ percent: pool === 'flash' ? 98 : 1, of: 'the week', until: 1793000000 })
  const w = world({ source: (pool) => (pool === 'flash' ? 'antigravity' : 'subscription'), said: 'gemini-3.8-flash high off', quota,
    runs: [{ answer: 'READY x\n', tokens: 1 }] })
  await session(w, 'Sweep.', 'docsweep')
  assert.deepEqual([w.skipped, argonRun(w, 0)], [[], 'gemini-3.8-flash-high'])
})

test('Flash refused: the docs sweep goes on at once on the subscription with no Gemini model, and the log names what ran', async () => {
  const w = world({ source: (pool) => (pool === 'flash' ? 'antigravity' : 'subscription'), said: 'gemini-3.8-flash high off',
    runs: [{ answer: '', err: QUOTA }, { answer: 'READY x\n' }] })
  await session(w, 'Sweep.', 'docsweep')
  assert.deepEqual(w.calls.map((c) => c.bin), ['agy', 'claude'])
  assert.equal(w.calls[1].args.includes('--model'), false)
  assert.deepEqual(w.refusals.map((r) => r[2]), ['flash'])   // its own pool rests, not Argon's
  assert.match(w.said.at(-1), /default · high · workflows off$/)
})

test('a docs sweep or triage on a Claude model stays on the Claude pool; a groom with a Gemini setting too; a build still has Argon second', async () => {
  for (const label of ['docsweep', 'triage']) {
    const w = world({ source: 'both', said: 'sonnet medium off', runs: [{ answer: 'READY x\n', tokens: 1 }] })
    await session(w, 'Sweep.', label)
    assert.deepEqual(bins(w), ['agy:claude-sonnet-5-5-medium'], label)
  }
  const groom = world({ source: 'both', said: 'gemini-3.8-flash high off', runs: [{ answer: 'READY x\n', tokens: 1 }] })
  await session(groom, 'Groom.', 'groom')
  assert.deepEqual(bins(groom), ['agy:claude-sonnet-5-5-high'])
  const build = world({ source: 'both', said: 'opus medium off', runs: [{ answer: '', err: QUOTA }, { answer: 'READY x\n' }] })
  await session(build, 'Build.', 'build')
  assert.deepEqual([argonRun(build, 0), argonRun(build, 1)], ['claude-opus-5-5-medium', 'gemini-4-argon-medium'])
})

test('both pools resting or off: a build runs on Claude Code at once', async () => {
  const w = world({ source: 'subscription' })
  await session(w, 'Do it.', 'build')
  assert.deepEqual(w.calls.map((c) => c.bin), ['claude'])
})

test('the log names what runs next after a refusal: Argon after the Claude pool, Claude Code after Argon (2026-11-04)', async () => {
  const w = world({ source: 'both', runs: [{ answer: '', err: QUOTA }, { answer: '', err: QUOTA }, { answer: 'READY x\n' }] })
  await session(w, 'Do it.', 'build')
  const lines = w.said.filter((l) => l.includes('stopped partway'))
  assert.deepEqual(lines, ["  build session: Antigravity stopped partway: it goes on at once on Antigravity's Argon",
    '  build session: Antigravity stopped partway: it goes on at once as a Claude Code session'])
})

test('a pool with under 10 % left is skipped: a build goes to the next step, 12 % runs on Argon (2026-11-04)', async () => {
  const left = (percent) => (pool) => pool === 'gemini' ? { percent, of: 'the week', until: 1793000000 } : null
  const argon = (pool) => pool === 'gemini' ? 'antigravity' : 'subscription'      // only Argon on
  const low = world({ source: argon, quota: left(5), runs: [{ answer: 'READY x\n' }] })
  await session(low, 'Do it.', 'build')
  assert.deepEqual([low.skipped, low.calls.map((c) => c.bin)], [[['gemini', 5]], ['claude']])
  const both = world({ source: 'both', quota: () => ({ percent: 5, of: 'the week', until: 1793000000 }), runs: [{ answer: 'READY x\n' }] })
  await session(both, 'Do it.', 'build')
  assert.deepEqual([both.skipped.length, both.calls.map((c) => c.bin)], [2, ['claude']])
  const ok = world({ source: argon, quota: left(12), runs: [{ answer: 'READY x\n', tokens: 1 }] })
  await session(ok, 'Do it.', 'build')
  assert.deepEqual([ok.skipped, argonRun(ok, 0)], [[], 'gemini-4-argon-high'])
})
