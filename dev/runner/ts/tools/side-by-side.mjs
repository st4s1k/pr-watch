// run-queue.sh side-by-side <built.png> <mockup.png> --out <picture.png>: the built part next to its accepted mockup,
// in one picture (pictures/side-by-side.mjs; its -h says every option)

export const USAGE = {
  args: '<built.png> <mockup.png> --out <picture.png>',
  help: 'the built part next to its accepted mockup, in one picture (pictures/sidebyside.ts says all; -h lists every option).',
}

export { main } from '../../../pictures/side-by-side.mjs'
