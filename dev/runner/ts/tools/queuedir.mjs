// run-queue.sh queuedir <ensure|sync|done|remove|replace> ...: the queue folder by hand and for the runner
// (runner/ts/queuedir.mjs says each call). Exit status 0 when it went, else 1
import { run } from '../queuedir.mjs'

export const USAGE = {
  args: '<ensure|sync|done|drop|remove|replace|park|unpark|retry|later|queue-it|parkinbox> ...',
  help: 'the queue folder by hand and for the runner; a wrong call says each form (runner/ts/queuedir.mjs). Exit 0 when it went, else 1.',
}

export const main = (args) => (run(args) ? 0 : 1)
