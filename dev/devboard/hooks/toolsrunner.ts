// The tools runner's state in words (tmux pr-watch-tools-runner, runner/tools-runner.sh; run-queue.sh progress's tools.runner),
// and its tone where it is not a calm one: the board's NOW card. Pure, no $.
import type { Tone } from './model.ts'

const TOOLS_STATE: Record<string, [string, Tone?]> = {
  building: ['building'], running: ['running'], waiting: ['waiting for an item'],
  paused: ['waits for room', 'warning'], stopping: ['stops after this item', 'warning'],
  stopped: ['stopped', 'error'], off: ['not running', 'warning'], restarting: ['restarts after this item'],
}

export const toolsState = (state: string) => {
  const [word, tone] = TOOLS_STATE[state] || [state]
  return { word, tone }
}
