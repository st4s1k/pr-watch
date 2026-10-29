// The VendorWorld of runner/ts/vendored.ts, for real: the list and the files in the release's own dashboard/vendor/
// (the tests job's checkout), and OSV-Scanner on a lock file in a temp folder. OSV-Scanner exits 1 when it finds holes.
import { spawnSync } from 'node:child_process'
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { firstLine } from './world.mjs'

export function vendorWorld(f) {
  const dir = join(f.test, 'dashboard', 'vendor')
  return {
    vendorFiles: () => {                            // a release with no such folder: nothing to look at
      if (!existsSync(dir)) return { listed: [], files: [] }
      return { listed: JSON.parse(readFileSync(join(dir, 'VENDORED.json'), 'utf8')), files: readdirSync(dir) }
    },
    osv: (lock) => {
      const work = mkdtempSync(join(tmpdir(), 'osv-'))
      try {
        writeFileSync(join(work, 'package-lock.json'), lock)
        const ran = spawnSync('osv-scanner', ['--format', 'json', '-L', join(work, 'package-lock.json')], { encoding: 'utf8' })
        if (ran.error?.code === 'ENOENT') return { missing: true }
        if (ran.status !== 0 && ran.status !== 1) return { failed: firstLine(ran.stderr ?? '') || `exit ${ran.status}` }
        return { json: ran.stdout ?? '' }
      } finally {
        rmSync(work, { recursive: true, force: true })
      }
    },
  }
}
