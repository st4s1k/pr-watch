// A long-lived loop's code as one stamp, so it can start again on new files when a tools ship changed them (the
// watchdog, the tests job): the runner's TypeScript (not its tests) and the board's readers it reads with, each file's
// name, time and size in one line.
import { readdirSync, statSync } from 'node:fs'
import { dirname, join } from 'node:path'

// When a file was last written to; a path with one * in its last part (suite-*.log): the newest file that fits
export const mtime = (path) => {                    // null when none
  try {
    if (!path.includes('*')) return statSync(path).mtimeMs
    const [head, tail] = path.slice(dirname(path).length + 1).split('*')
    const at = readdirSync(dirname(path)).filter((n) => n.startsWith(head) && n.endsWith(tail)).map((n) => statSync(join(dirname(path), n)).mtimeMs)
    return at.length ? Math.max(...at) : null
  } catch {
    return null
  }
}

export function codeStamp(t) {
  const dirs = [join(t, 'runner', 'ts'), join(t, 'devboard', 'hooks', 'reader'), join(t, 'devboard', 'hooks')]
  const files = dirs.flatMap((d) => {
    try {
      return readdirSync(d).filter((n) => /\.(ts|mjs)$/.test(n)).map((n) => join(d, n))
    } catch {
      return []
    }
  })
  return files.sort((a, b) => Number(a > b) - Number(a < b)).map((p) => `${p}:${mtime(p)}`).join(' ')
}
