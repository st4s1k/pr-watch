// state/api-credit.json for the SETTINGS card's API credit line (runner/ts/apicredit.ts writes it): each part checked,
// none when the file is missing
import type { ApiCredit } from '../model.ts'
import { hm, iso } from './clock.ts'
import { asRecord, readJson, str, type Io } from './io.ts'

const num = (v: unknown, or: number) => (typeof v === 'number' && Number.isFinite(v) && v >= 0 ? v : or)

export async function readCredit(io: Io, path: string): Promise<ApiCredit | undefined> {
  const json = await readJson(io, path)
  if (json === undefined) return undefined
  const o = asRecord(json)
  const at = iso(o.used_up_at)
  return { spent: num(o.spent, 0), limit: num(o.limit, 200), ends: str(o.ends) || '2026-11-25', used_up: at ? hm(at) : '' }
}
