// run-queue.sh egui-version [--accept]: says whether the egui skill's references (skills/egui/references/) are for the
// latest published egui crates (crates.io). With no argument, when the skill loads: one line, current or STALE with what
// to do. Always exits 0, so the skill always loads; offline, it says so and the references stand. It also says when this
// repo's Cargo files use an older egui than the references describe. --accept stamps references/VERSIONS with the
// latest versions, after the references were rewritten for them. Versions compare by minor (0.37), since egui breaks
// its API per minor.
import { spawnSync } from 'node:child_process'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join, sep } from 'node:path'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '[--accept]',
  help: "says whether the egui skill's references are for the latest egui crates (crates.io): one line, current or STALE. Always exit 0.\n" +
    '--accept stamps the references with the latest versions, after they were rewritten for them.',
}

const GIT = '/usr/bin/git'   // a fixed path, not a search through PATH
const CRATES = ['egui', 'eframe', 'egui_extras', 'egui_kittest', 'egui_plot']

const byMinor = (a, b) => a.localeCompare(b, 'en', { numeric: true })   // 0.9 before 0.10
const minor = (v) => /^\D*(\d+)\.(\d+)/.exec(v ?? '')?.slice(1, 3).join('.') ?? null

// crate -> latest stable version on crates.io; throws when offline
const latest = async () => Object.fromEntries(await Promise.all(CRATES.map(async (c) => {
  const res = await fetch(`https://crates.io/api/v1/crates/${c}`,
    { headers: { 'User-Agent': 'pr-watch-egui-skill' }, signal: AbortSignal.timeout(5000) })
  if (!res.ok) throw new Error(`crates.io said ${res.status} for ${c}`)
  return [c, (await res.json()).crate.max_stable_version]
})))

// crate -> minors this repo's Cargo.lock and Cargo.toml files use, outside target/ folders
const used = (skill) => {
  const ran = spawnSync(GIT, ['-C', skill, 'ls-files', '--full-name', '--', '*Cargo.lock', '*Cargo.toml'], { encoding: 'utf8' })
  const top = spawnSync(GIT, ['-C', skill, 'rev-parse', '--show-toplevel'], { encoding: 'utf8' })
  if (ran.status !== 0 || top.status !== 0) return {}
  const found = {}
  for (const rel of ran.stdout.split('\n').filter(Boolean)) {
    const file = join(top.stdout.trim(), rel)
    if (rel.split('/').includes('target') || !existsSync(file)) continue
    const text = readFileSync(file, 'utf8')
    const pairs = rel.endsWith('Cargo.lock')
      ? [...text.matchAll(/name = "([\w-]+)"\nversion = "([^"]+)"/g)].map((m) => [m[1], m[2]])
      : [...text.matchAll(/^[ \t]*([\w-]+)[ \t]*=[ \t]*(?:"([^"]+)"|\{[^}]*version[ \t]*=[ \t]*"([^"]+)")/gm)].map((m) => [m[1], m[2] ?? m[3]])
    for (const [name, v] of pairs) if (CRATES.includes(name) && minor(v)) (found[name] ??= new Set()).add(minor(v))
  }
  return found
}

const stamped = (stamp) => existsSync(stamp)
  ? Object.fromEntries(readFileSync(stamp, 'utf8').split('\n').filter((l) => l.trim()).map((l) => l.trim().split(/\s+/)))
  : {}

async function check(args) {
  const skill = join(folders().t, 'skills', 'egui')
  const stamp = join(skill, 'references', 'VERSIONS')
  let now = {}
  let offline = ''
  try {
    now = await latest()
  } catch (error) {
    offline = error.message
  }
  if (args.includes('--accept')) {
    if (!offline) {
      writeFileSync(stamp, CRATES.map((c) => `${c} ${minor(now[c])}\n`).join(''))
      console.log('egui skill: references stamped for ' + CRATES.map((c) => `${c} ${minor(now[c])}`).join(', '))
    } else console.log(`egui skill: offline (${offline}); nothing stamped.`)
    return 0
  }
  const had = stamped(stamp)
  const refs = Object.entries(had).map(([c, v]) => `${c} ${v}`).join(', ')
  const lines = []
  if (offline) lines.push(`egui skill: crates.io not reached (${offline}); references are for ${refs}.`)
  else {
    const stale = CRATES.filter((c) => minor(now[c]) !== had[c])
    if (stale.length) {
      lines.push('egui skill: STALE. Newer on crates.io: ' + stale.map((c) => `${c} ${now[c]} (references: ${had[c] ?? 'none'})`).join('; ')
        + '. Refresh now, then go on: for each, get its source with `curl -sL https://static.crates.io/crates/<crate>/<crate>-<version>.crate'
        + ` | tar xz -C <a scratch folder>\`, read its CHANGELOG.md and src/, rewrite ${skill}${sep}references/ and the Versions line`
        + ' of SKILL.md, run dev/run-queue.sh egui-version --accept, and commit the skill.')
    } else lines.push(`egui skill: current, references match the latest on crates.io (${refs}).`)
  }
  const behind = Object.entries(used(skill)).filter(([c, v]) => had[c] && [...v].sort(byMinor).at(-1) !== had[c])
    .map(([c, v]) => `${c} ${[...v].sort(byMinor).join('/')}`)
  if (behind.length) lines.push(`This repo's Cargo files use ${behind.join(', ')}, not the references' version: mind the differences, or move the crate up.`)
  console.log(lines.join('\n'))
  return 0
}

// Never stops the skill from loading
export const main = (args) => check(args).catch((error) => {
  console.log(`egui skill: version check failed (${error.message}); compare references/VERSIONS with crates.io by hand.`)
  return 0
})
