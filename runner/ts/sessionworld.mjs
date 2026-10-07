// One Claude session's world (runner/ts/session.ts), read and written for real: the lane's settings
// (runner/settings.py), the answer files in sessions/, claude itself with its stream through runner/live.py, what it
// cost (usage/usage.py), the file the bash side reads its end from; the waits are waitsworld.mjs's. Its folders come
// from the runner, as ts passes them (runner/ts.sh); <dir>: the folder the session runs in.
import { spawn } from 'node:child_process'
import { appendFileSync, closeSync, mkdirSync, openSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { isoSeconds } from '../../devboard/hooks/reader/clock.ts'
import { session, settingsOf } from './session.ts'
import { waitsWorld } from './waitsworld.mjs'
import { python, readText } from './world.mjs'

const fileStamp = (at) => isoSeconds(at).replace(/[-:]/g, '').replace('T', '-')   // 20261007-143005, this Mac's time

const ended = (child) => new Promise((done) => {    // the process ended, or never started
  child.once('close', done)
  child.once('error', done)
})

// claude <args> in <dir>, its stream into live.py <answer> <label> (both children of this node, as the board's Watch
// finds them: live.py names the session), its stderr added to <answer>.err, its pid in <answer>.pid while it runs (the
// dev board's Pause and Stop end it by that pid)
async function runClaude(f, dir, answer, label, args) {
  const live = spawn('/usr/bin/python3', [join(f.t, 'runner', 'live.py'), answer, label],
    { stdio: ['pipe', 'inherit', 1] })            // its errors on the tmux pane, as from bash
  const err = openSync(answer + '.err', 'a')
  const claude = spawn('claude', args, { cwd: dir, stdio: ['inherit', live.stdin, err] })
  closeSync(err)
  live.stdin.destroy()                              // claude has its own end of the pipe: live.py reads to its end
  claude.once('error', (e) => appendFileSync(answer + '.err', `claude: ${e.message}\n`))
  if (claude.pid) writeFileSync(answer + '.pid', claude.pid + '\n')
  await Promise.all([ended(claude), ended(live)])
  rmSync(answer + '.pid', { force: true })
}

// The SessionWorld of runner/ts/session.ts; <got>: the file the bash side reads the session's end from ('': a part in
// node runs the session, no bash side waits for it)
export function sessionWorld(f, dir, got) {
  return {
    ...waitsWorld(f),
    lane: f.lane,
    held: f.held,
    now: () => new Date(),
    settings: () => settingsOf(python(join(f.t, 'runner', 'settings.py'), f.lane, '--says-default').out),
    answerFile: (label) => {
      mkdirSync(join(f.t, 'sessions'), { recursive: true })
      return join(f.t, 'sessions', `${fileStamp(new Date())}-${label}.txt`)
    },
    started: (answer) => {                          // node failing after this: the bash side does not run it again
      if (got) writeFileSync(got, answer + '\n')
    },
    write: (path, text) => writeFileSync(path, text),
    read: readText,
    claude: (answer, label, args) => runClaude(f, dir, answer, label, args),
    usage: (since) => python(join(f.t, 'usage', 'usage.py'), '--since', since).out,
  }
}

// A Claude session in <dir> for a part that runs in node (the errors loop, the groom): session(<task>, <label>)
export const sessionIn = (f, dir) => (task, label) => session(sessionWorld(f, dir, ''), task, label)
