// run-queue.sh session-window (tools/session-window.mjs): the AppleScript that opens a runner's session in Ghostty is
// built from the pid's digits and the label's plain characters only. Nothing runs.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { sessionScript } from '../tools/session-window.mjs'

test('the script opens a Ghostty window that follows the pid', () => {
  assert.equal(sessionScript('/dev', '84603', 'build'),
    'tell application "Ghostty" to new window with configuration {command:"/dev/run-queue.sh follow 84603 \'build\'"}')
})

test('quotes and shell marks in the pid or the label never reach the command', () => {
  const script = sessionScript('/dev', '12; rm -rf', `a" & do shell script "x' $(y)`)
  assert.ok(script.includes('follow 12 '))
  assert.ok(!/[$();&]/.test(script.split('follow ')[1]))
  assert.equal(script.split('"').length, 5)   // the tell line's own four quote marks, no more
})
