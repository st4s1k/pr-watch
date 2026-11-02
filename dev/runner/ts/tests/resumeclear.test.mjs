// The dev session's hook after /clear (run-queue.sh resume-after-clear, dev/hooks/resumeclear.ts): in the pr-watch-dev
// session it has "resume" typed into the terminal and hands Claude the top block of resume-here.md; other sessions, and
// starts other than /clear, get nothing. The records sit in a temp CLAUDE_CONFIG_DIR; a made-up sender stands for the
// AppleScript call into Ghostty; /settle's hand-over (state/settle-handover.md, board-window settle) is read once. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { setTimeout as wait } from 'node:timers/promises'
import { fileURLToPath } from 'node:url'
import { tempDir } from './tempdir.mjs'

const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))
const NOTES = `# Now (2026-10-20 ~22:45, pr-watch-dev, before /clear)

- Cron ae49b8ae checks the PRs.
- Waits for the maintainer: the state map mockup.

## Earlier

- 17:35 an old line.

# Now (2026-10-19 ~15:50, pr-watch-dev)

- older still.
`

// A config folder of the test's own with <pid>'s record named <name>, the notes, the sender; the hook run on a
// SessionStart of <source>: what it handed Claude ({} for nothing), and what the child typed (after <ms>)
function world(it) {
  const cfg = tempDir(it, 'resumeclear')
  mkdirSync(join(cfg, 'sessions'))
  writeFileSync(join(cfg, 'resume-here.md'), NOTES)
  const typed = join(cfg, 'typed.txt')
  const sender = join(cfg, 'sender.sh')
  writeFileSync(sender, `#!/bin/sh\necho "$@" >> '${typed}'\n`)
  chmodSync(sender, 0o755)
  const tools = join(cfg, 'dev')                     // PR_WATCH_TOOLS: its state/ holds /settle's hand-over
  mkdirSync(join(tools, 'state'), { recursive: true })
  return {
    handover: join(tools, 'state', 'settle-handover.md'),
    record: (pid, sessionId, name) => writeFileSync(join(cfg, 'sessions', `${pid}.json`), JSON.stringify({ pid, sessionId, name })),
    run: (source = 'clear', sid = 'new-id') => {
      const r = spawnSync(process.execPath, ['--no-warnings', CLI, 'resume-after-clear', join(cfg, 'resume-here.md')],
        { input: JSON.stringify({ hook_event_name: 'SessionStart', source, session_id: sid }), encoding: 'utf8',
          env: { ...process.env, CLAUDE_CONFIG_DIR: cfg, PR_WATCH_TOOLS: tools, RESUME_SENDER: sender, RESUME_DELAY: '0' } })
      assert.equal(r.status, 0, r.stderr)
      return r.stdout.trim() ? JSON.parse(r.stdout).hookSpecificOutput : {}
    },
    typed: async (ms = 20000) => {                    // the child is detached: wait for it
      for (let waited = 0; waited < ms; waited += 100) {
        if (existsSync(typed)) return readFileSync(typed, 'utf8').trim()
        await wait(100)
      }
      return ''
    },
  }
}

test('the dev session resumes by itself with the top block only', async (it) => {
  const w = world(it)
  w.record(4242, 'new-id', 'pr-watch-dev')
  const out = w.run()
  assert.equal(out.hookEventName, 'SessionStart')
  assert.equal('initialUserMessage' in out, false)              // Claude Code ignores it in an interactive session
  assert.equal(await w.typed(), 'resume')                        // a detached child types it into the terminal
  for (const said of ['types "resume" for them', 'Cron ae49b8ae checks the PRs.', 'the state map mockup']) {
    assert.ok(out.additionalContext.includes(said), said)
  }
  for (const not of ['an old line', 'older still']) assert.ok(!out.additionalContext.includes(not), not)
})

test('a record not yet on the new id is found by its process', async (it) => {
  const w = world(it)
  w.record(process.pid, 'old-id', 'pr-watch-dev')               // this test runs the hook: its process is an ancestor
  w.run()
  assert.equal(await w.typed(), 'resume')
})

test('another session gets nothing, and only /clear counts', async (it) => {
  const w = world(it)
  w.record(4242, 'new-id', 'API-4664 · Implementing')
  assert.deepEqual(w.run(), {})
  assert.equal(await w.typed(500), '')
  const dev = world(it)
  dev.record(4242, 'new-id', 'pr-watch-dev')
  assert.deepEqual(dev.run('startup'), {})
})

test('the hand-over of /settle is handed once, then gone', async (it) => {
  const w = world(it)
  w.record(4242, 'new-id', 'pr-watch-dev')
  writeFileSync(w.handover, "# Settled: rows\n\nThe maintainer's message, answer it first:\nwhat about the build row numbers?\n")
  const out = w.run()
  for (const said of ['The hand-over of /settle', 'what about the build row numbers?', 'Cron ae49b8ae checks the PRs.']) {
    assert.ok(out.additionalContext.includes(said), said)
  }
  assert.equal(existsSync(w.handover), false)
  assert.ok(!w.run().additionalContext.includes('/settle'))    // without it: as before
  await w.typed()
})
