// What a build adds or changes, not committed yet, read with git in its folder (builddiff.ts says why; its pure part
// is there)
import { spawnSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { lines, names, newLines } from './builddiff.ts'

// git's output in the build folder, or '' when it fails (no commit yet: no diff); a name with * or [ is just a name
const git = (wt, ...args) => {
  const ran = spawnSync('git', ['--literal-pathspecs', '-c', 'core.quotePath=false', '-C', wt, ...args],
    { encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 })
  return ran.status === 0 ? ran.stdout : ''
}

// The files the build adds, not in git yet
const newFiles = (wt, ...paths) => names(git(wt, 'ls-files', '-z', '--others', '--exclude-standard', '--', ...paths))

// The files the build adds or changes, staged or not
export const changed = (wt) => new Set([...newFiles(wt), ...names(git(wt, 'diff', '-z', '--name-only', 'HEAD'))])

// A new file's lines; none for a picture, a font or a file gone since
function textLines(path) {
  let data
  try {
    data = readFileSync(path)
  } catch {
    return []
  }
  return data.includes(0) ? [] : lines(data.toString('utf8'))
}

// Each line the build adds under these paths, as [file, line number, text]: every line of a new file, the new lines
// of a changed one
export function added(wt, ...paths) {
  const found = newFiles(wt, ...paths).flatMap((name) => textLines(join(wt, name)).map((text, i) => [name, i + 1, text]))
  const touched = names(git(wt, 'diff', '-z', '--name-only', '--no-renames', '--diff-filter=AM', 'HEAD', '--', ...paths))
  for (const name of touched) {                      // added (staged) or changed; a moved file is added
    found.push(...newLines(git(wt, 'diff', '-U0', '--no-color', '--no-ext-diff', '--no-renames', 'HEAD', '--', name), name))
  }
  return found
}
