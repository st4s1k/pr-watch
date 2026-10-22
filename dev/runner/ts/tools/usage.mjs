// run-queue.sh usage [--gate [POINTS] [--cost C] [--running R] | --session SID.. | --since ISO | --series |
// --calibrate W F WEEK_RESET WINDOW_RESET]: Claude usage on this Mac, the usage gate before a build (exit 2: it waits)
// and the board's numbers (usage/usage.ts says each)
import { main as usage } from '../../../usage/usage.ts'
import { usageWorld } from '../../../usage/usageworld.mjs'
import { folders } from '../world.mjs'

export const main = (args) => usage(args, usageWorld({ tools: folders().t }))
