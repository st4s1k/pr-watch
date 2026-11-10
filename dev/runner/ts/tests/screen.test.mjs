// Nothing on the maintainer's screen (runner/ts/screen.ts): the rule every runner session gets says what it may not
// do and what to do instead; the --settings hand each Bash or Monitor command to the tools' screen guard
// (run-queue.sh screenguard). The guard itself is Rust's, and so are its tests (board-window/src/cmds/screenguard.rs,
// board-window/tests/screenguard.rs). Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { guardSettings, SCREEN_RULE } from '../screen.ts'

test('the rule: no window, no app, no open, no osascript, no NSWindow; the headless browser; a note; not /tmp', () => {
  for (const said of ['no window and no app', 'No `open`', 'no osascript that shows anything',
    'no NSApplication or NSWindow', 'tests/browser.py', 'pictures/shoot.py', 'only with --no-open',
    'write it down as a note for the maintainer',
    'scratchpad', 'never in /tmp', 'use the Read, Grep and Edit tools', '2026-10-07', '"caught me off guard"']) {
    assert.ok(SCREEN_RULE.includes(said), said)
  }
})

test("the settings: one PreToolUse hook on Bash and Monitor running the tools' screen guard", () => {
  assert.deepEqual(JSON.parse(guardSettings('/Users/me/code/pr-watch/dev')), { hooks: { PreToolUse: [{
    matcher: 'Bash|Monitor', hooks: [{ type: 'command',
      command: "'/Users/me/code/pr-watch/dev/run-queue.sh' screenguard" }] }] } })
  const odd = JSON.parse(guardSettings("/tmp/it's here")).hooks.PreToolUse[0].hooks[0].command
  assert.equal(odd, "'/tmp/it'\\''s here/run-queue.sh' screenguard")
})
