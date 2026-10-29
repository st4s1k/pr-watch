// run-queue.sh resume-after-clear [notes]: the dev session's SessionStart hook after /clear (dev/hooks/resumeclear.ts)

export const USAGE = {
  args: '[notes]',
  help: "the dev session's SessionStart hook after /clear (hooks/resumeclear.ts).",
}

export { main } from '../../../hooks/resumeclear.mjs'
