// The two master switches at the foot of the SETTINGS card (the maintainer, 2026-10-24 and 2026-10-25): what the API credit
// line says after its switch (the dollars spent, a link to the Console's billing; no balance, no limit, no end date:
// nothing can read them) and what the cloud line says (a link to claude.ai's usage page). Pure; reader/apicredit.ts reads
// state/api-credit.json, switches.ts runs the switches (run-queue.sh api-credit|cloud on|off).
import type { ApiCredit, BoardData } from './model.ts'
import { inEffect, shown, type Lane } from './settings.ts'
import type { TextSeg } from './text.ts'

export const BILLING = 'https://platform.claude.com/settings/billing'   // the Console's billing page: the credit's balance
export const USAGE = 'https://claude.ai/settings/usage'                  // claude.ai's usage page: the cloud credit and extra usage

// Dollars with cents: "$3.40"
export const money = (n: number) => '$' + n.toFixed(2)

const link = (t: string, href: string): TextSeg => ({ t, c: 'permission', href })

// What the API credit line says after the switch: on, the dollars; off, why or nothing to say; then the link
export function creditSegs(on: boolean, c: ApiCredit | undefined): TextSeg[] {
  const billing = link('Billing ↗', BILLING)
  if (on) return [{ t: `${money(c?.spent ?? 0)} spent · `, d: true }, billing]
  return c?.used_up ? [{ t: `used up at ${c.used_up} · `, d: true }, billing] : [billing]
}

// What the cloud line says after the switch: the link
export const cloudSegs = (): TextSeg[] => [link('Usage ↗', USAGE)]

// Runners that run now: the runner by its flag, each of the others when its state is neither stopped nor off
const UP: Record<Lane, (d: BoardData) => boolean> = {
  '': (d) => !!d.runner?.running,
  bugs: (d) => !!d.bugs?.runner && !['stopped', 'off'].includes(d.bugs.runner.state),
  testfix: (d) => !!d.testfix?.runner && !['stopped', 'off'].includes(d.testfix.runner.state),
  tools: (d) => !!d.tools?.runner && !['stopped', 'off'].includes(d.tools.runner.state),
  rust: (d) => !!d.rust?.runner && !['stopped', 'off'].includes(d.rust.runner.state),
}

// NOW's title says "on the API credit" only while at least one runner runs and every running one is on it
export function onCredit(d: BoardData): boolean {
  const s = shown(d)
  const up = (Object.keys(UP) as Lane[]).filter((lane) => UP[lane](d))
  return up.length > 0 && up.every((lane) => inEffect(s[lane].source, !!d.api_credit, !!d.cloud_on) === 'api')
}
