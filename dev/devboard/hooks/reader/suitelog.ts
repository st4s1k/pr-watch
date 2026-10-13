// The tests job's suite log of a release, for the board's Suite log pane (the maintainer: "is there a way to see the
// suite log in devboard? as a popup if it is supported maybe?"). What failed first: each failed test (its class and
// name, the last frame of its traceback and the error's first lines) and each check of tests/run.sh that failed, from
// the rerun when it ran tests and failed too, else from the full run. Then the whole log: the full run's, then the
// rerun's, its last LINES lines (the cut ones counted). The log is sessions/suite-<sha7>.log of the release's commit.
import type { SuiteLog } from '../model.ts'
import { checks, HEAD, isError, SEP } from './failedtests.ts'
import { out, splitLines, type Io } from './io.ts'
import { filesOf } from './paths.ts'

const LINES = 4000                                   // the whole log, from its end: a full run is about 2,600
const SHOWN = 6                                      // lines a failure shows

// Each failed test once, in the log's order, with the last frame of its traceback and the error's first lines
function failures(lines: string[], test: string) {
  const found: SuiteLog['failed'] = []
  const seen = new Set<string>()
  let i = 0
  while (i < lines.length) {
    const m = HEAD.exec(lines[i]!)
    if (!m) {
      i += 1
      continue
    }
    const name = m[3]!.replace('tests.', '') + '.' + m[2]
    let j = i + 1
    while (j < lines.length && !lines[j]!.startsWith('Traceback') && !HEAD.test(lines[j]!)) j += 1   // its docstring and the dashes
    const block: string[] = []
    let k = j + 1
    while (k < lines.length && !SEP.test(lines[k]!) && !HEAD.test(lines[k]!)) block.push(lines[k++]!)
    const at = block.findIndex(isError)
    const shown = at >= 0 ? block.slice(Math.max(0, at - 2)) : block.slice(-3)
    if (!seen.has(name)) {
      seen.add(name)
      found.push({ name, lines: shown.filter((l) => l.trim()).map((l) => l.trimEnd().replaceAll(test, '')).slice(0, SHOWN) })
    }
    i = k
  }
  return found
}

const failed = (lines: string[], test: string) =>
  [...failures(lines, test), ...checks(lines).map((c) => ({ name: c.name, lines: [c.words, ...c.where] }))]

const relative = (path: string, root: string) => (path.startsWith(root + '/') ? path.slice(root.length + 1) : path)

export async function suiteLog(io: Io, tag: string, given = ''): Promise<SuiteLog> {
  const f = filesOf(io)
  let path = given
  if (!path) {
    const sha = await out(io, 'git', '-C', f.repo, 'rev-list', '-n1', tag)
    path = sha ? f.answers + '/suite-' + sha.slice(0, 7) + '.log' : ''
  }
  const text = path ? await io.read(path) : null
  if (text === null) {
    return { tag, path, failed: [], log: [], cut: 0,
      missing: 'No suite log for ' + tag + (path ? ': ' + relative(path, io.tools) + ' is gone.' : '.') }
  }
  const full = splitLines(text)
  const again = await io.read(path + '.rerun')
  const rerun = again === null ? null : splitLines(again)
  const ran = !!rerun && rerun.some((l) => /^Ran [1-9]\d* tests?/.test(l)) && !rerun.some((l) => l.startsWith('ALL CHECKS PASSED'))
  const whole = [...full, ...(rerun?.length ? ['', '── the rerun of the failed tests alone ' + '─'.repeat(40), ...rerun] : [])]
  return { tag, path: relative(path, io.tools), failed: failed(ran ? rerun! : full, f.test + '/'), log: whole.slice(-LINES),
    cut: Math.max(0, whole.length - LINES), missing: '' }
}
