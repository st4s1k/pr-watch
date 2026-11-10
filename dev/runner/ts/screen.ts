// Nothing a runner session does shows on the maintainer's screen. The maintainer, 2026-10-07, when a build's Swift
// probe opened a window over the terminal: "caught me off guard". Every session's prompt gets SCREEN_RULE after its
// task (session.ts), and each command it runs (Bash, Monitor) goes through the screen guard first (run-queue.sh
// screenguard, board-window/src/cmds/screenguard.rs: a PreToolUse hook, given to claude with --settings), which refuses the ones
// that would show something.

// The words every runner session gets: build, fix, rebase, triage, doctor, groom
export const SCREEN_RULE = 'Nothing on the maintainer\'s screen (the maintainer, 2026-10-07, when a build\'s test ' +
  'window appeared over the terminal: "caught me off guard"): no window and no app. No `open` (of a file, a folder, ' +
  'a link or an app), no osascript that shows anything, no NSApplication or NSWindow (a Swift probe included). ' +
  'Pictures and page checks only through PR Watch\'s headless browser (tests/browser.py) or the tools\' ' +
  'pictures/shoot.py (pictures/mock.py and panel-states.py only with --no-open); a check that needs another engine ' +
  '(WebKit, Safari, a real window) is not run: write it down as a note for the maintainer instead. Temporary files ' +
  'go in your session\'s scratchpad or in your folder (gone before you commit), never in /tmp. A guard refuses a ' +
  'command that names NSWindow or NSApplication, or runs open or osascript; to read or change code that names ' +
  'them, use the Read, Grep and Edit tools.'

const quoted = (s: string) => `'${s.replaceAll("'", "'\\''")}'`   // one word for the shell

// claude's --settings for every runner session: the tools folder <t>'s screen guard (run-queue.sh screenguard) sees
// each command a Bash or a Monitor call runs, before it runs
export const guardSettings = (t: string) => JSON.stringify({ hooks: { PreToolUse: [{ matcher: 'Bash|Monitor',
  hooks: [{ type: 'command', command: `${quoted(`${t}/run-queue.sh`)} screenguard` }] }] } })
