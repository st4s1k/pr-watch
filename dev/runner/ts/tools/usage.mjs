// run-queue.sh usage [--gate [POINTS] [--cost C] [--running R] | --session SID.. | --since ISO |
// --calibrate W F WEEK_RESET WINDOW_RESET]: Claude usage on this Mac, the usage gate before a build (exit 2: it waits)
// (usage/usage.ts says each). The plain run, --series and --figures are Rust's: prw-dev run usage
import { main as usage } from '../../../usage/usage.ts'
import { usageWorld } from '../../../usage/usageworld.mjs'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '[--gate [POINTS] [--cost C] [--running R] | --session SID.. | --since ISO | --calibrate W F WEEK_RESET WINDOW_RESET]',
  help: 'Claude usage on this Mac in % of the week; --gate is the usage gate before a build (exit 2: it waits). usage/usage.ts says each. The plain run, --series and --figures are Rust\'s (prw-dev run usage).',
}

export const main = (args) => usage(args, usageWorld({ tools: folders().t }))
