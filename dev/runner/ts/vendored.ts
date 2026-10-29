// The bundled third-party files (dashboard/vendor/) against known security holes (the maintainer, 2026-10-27: "Queue
// it"). dashboard/vendor/VENDORED.json lists each file's library and version; the tests job gives that list to
// OSV-Scanner once per run, and a hole becomes one bug item. No OSV-Scanner: one queue.log line, no failure. Pure: the
// runner's world comes in as a VendorWorld, the real one in vendorworld.mjs.
import type { Item, World } from './bugitems.ts'

export type Vendored = { file: string; package: string; version: string }
export type Hole = { package: string; version: string; fixed: string; id: string; summary: string }

export type VendorWorld = Pick<World, 'say'> & {
  add(item: Item, lane: 'bugs'): { ok: boolean; said: string }   // queue-add, in the bugs queue
  vendorFiles(): { listed: Vendored[]; files: string[] }   // the list, and the files in dashboard/vendor/
  osv(lock: string): { missing?: true; json?: string; failed?: string }   // OSV-Scanner on a package-lock.json text
}

// The vendored files the list does not name (licence files are not code)
export const unlisted = (files: string[], listed: Vendored[]) =>
  files.filter((f) => !f.startsWith('LICENSE') && f !== 'VENDORED.json' && !listed.some((l) => l.file === f))

// The list as an npm lock file: the form OSV-Scanner reads
export function lockOf(listed: Vendored[]): string {
  const packages: Record<string, { version: string }> = {}
  for (const l of listed) packages[`node_modules/${l.package}`] = { version: l.version }
  return JSON.stringify({ lockfileVersion: 3, packages }, null, 1)
}

type Osv = { results?: { packages?: { package: { name: string; version: string }; vulnerabilities?: {
  id: string; summary?: string; affected?: { ranges?: { events?: { fixed?: string }[] }[] }[] }[] }[] }[] }

// The holes in OSV-Scanner's JSON answer: one per package, version and advisory
export function holesOf(json: string): Hole[] {
  const out: Hole[] = []
  for (const r of (JSON.parse(json) as Osv).results ?? []) for (const p of r.packages ?? []) for (const v of p.vulnerabilities ?? []) {
    const fixed = (v.affected ?? []).flatMap((a) => a.ranges ?? []).flatMap((x) => x.events ?? []).find((e) => e.fixed)?.fixed
    out.push({ package: p.package.name, version: p.package.version, fixed: fixed ?? 'none yet', id: v.id, summary: v.summary ?? '' })
  }
  return out
}

// The bug item of one hole, found on release <tag>
export function holeItem(h: Hole, tag: string): Item {
  const title = `${h.package} ${h.version} has a known security hole (${h.id}).`
  const text = `**${title}** *(S · bug)* Found by the tests job on release ${tag}: OSV-Scanner on dashboard/vendor/. ` +
    `${h.summary} Fixed in ${h.fixed}. Replace the bundled file and its line in dashboard/vendor/VENDORED.json.\n`
  return { name: 'osv-' + `${h.package}-${h.version}-${h.id}`.replace(/[^A-Za-z0-9]+/g, '-'), title, text }
}

// One look after a run on release <tag>. Never throws: a scanner that cannot run is a line, not a stop
export function vendorLook(w: VendorWorld, tag: string): void {
  try {
    const { listed, files } = w.vendorFiles()
    if (!listed.length && !files.length) return   // no dashboard/vendor/ in this release
    const left = unlisted(files, listed)
    if (left.length) w.say(`osv ${tag}: not in dashboard/vendor/VENDORED.json: ${left.join(', ')}`)
    const ran = w.osv(lockOf(listed))
    if (ran.missing) return void w.say(`osv ${tag}: OSV-Scanner is not installed, vendor files not checked`)
    if (ran.failed || ran.json === undefined) return void w.say(`osv ${tag}: failed, ${ran.failed ?? 'no answer'}`)
    for (const h of holesOf(ran.json)) w.say(`  osv ${tag}: ${h.package} ${h.version} ${h.id}: ${w.add(holeItem(h, tag), 'bugs').said}`)
  } catch (e) {
    w.say(`osv ${tag}: failed, ${String((e as Error).message ?? e).split('\n')[0]}`)
  }
}
