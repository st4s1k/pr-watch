// run-queue.sh limit-alert: one macOS notification when the week's Claude limit really blocks, then it ends (looks every
// 5 min; usage/limit-alert.mjs)
import { limitAlert } from '../../../usage/limit-alert.mjs'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '',
  help: "one macOS notification when the week's Claude limit really blocks, then it ends (it looks every 5 min).",
}

export const main = () => limitAlert(folders().log)
