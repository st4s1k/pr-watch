// The daily docs sweep (run-queue.sh docsweep: state/docsweep.json): when it looked and how many pages it queued a fix
// for; null before the first
import type { DocsSweep } from '../model.ts'
import { iso, when } from './clock.ts'
import { asRecord, readJson, type Io } from './io.ts'
import type { Files } from './paths.ts'

export async function docsSweep(io: Io, f: Files): Promise<DocsSweep | null> {
  const r = asRecord(await readJson(io, f.at('docsweep.json')))
  const at = iso(r.at)
  if (!at) return null
  return { when: when(at, io.now), queued: Array.isArray(r.queued) ? r.queued.length : 0 }
}
