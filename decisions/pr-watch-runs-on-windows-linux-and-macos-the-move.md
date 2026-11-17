---
name: pr-watch-runs-on-windows-linux-and-macos-the-move
date: 2026-10-29
section: how-we-build
state: in force
---

# PR Watch runs on Windows, Linux and macOS; the move to Rust makes it so (2026-10-29).

The maintainer's main
machine is Windows. From now on every Rust piece builds and passes its tests on all three systems, and no new
macOS-only code is written. What differs per system sits behind one core adapter each, with a stand-in for tests.
That is a session's terminal, starting at login, notifications, the state folder's place, the updater and watching
files. The window moves to Tauri (the stack agreed on 2026-10-13). It uses the system's own web view, with the menu
bar on the Mac and the tray on Windows and Linux. The page is in Preact TSX built by Vite. Tauri replaces the Swift
app. Then (2026-10-29): the page moves to htmx instead, card by card ("The page moves to htmx, card by card").
Windows and Linux work once the backend's Python and the Swift app are gone; the order is in
dev/specs/rust-migration.md.
Then (2026-10-30): the order after the switch is first the Rust done right (the best code, fast, no leaks). Then comes
Windows (the Windows PC runner included). Neither starts now; the Rust lane keeps its bandaid pace until the switch.
On the Rust done right's list is how prw reads its words. Until the switch it stays the hand-written parser
(`core/src/wire.rs`, 145 lines on 2026-10-30, about 80 flags; the spec's "Not taken: clap"). Then: past about 300
lines, or with no `--help`, it moves to clap's derive. That gives help, errors and completions, a longer build and
about 0.5 to 1 MB more. Else it uses lexopt under our own parser (one small crate, no others; it handles `--x=y`,
`-abc`, `--`). The maintainer, 2026-10-30: "I was about to suggest using clap, but it seems like a heavy library",
then "yes, add it". Between the Rust done right and Windows, PR Watch runs more than one AI coding provider, each by
its subscription or an API key. It uses ACP (Agent Client Protocol, the open standard T3 Code and Zed use). Claude
goes through claude-agent-acp, Antigravity through Google's own ACP agent, and Codex, Gemini CLI or others from the
ACP Registry. prw becomes the ACP client. Sessions run headless, so `prw attach` and the session's screen show its
messages instead of a terminal. The guard answers each tool's permission request by the job's rules, the same for
every provider. The skills go with the task as text or through AGENTS.md. Each provider has its own usage limit, in a
fallback order (Claude, then Antigravity, then an API key with a spending cap). It replaces the session layer
rust-sessions built (prw host and attach on a terminal). Nothing of it starts before the switch. The maintainer,
2026-10-30: "would be nice to have pr watch support multiple ai coding providers subscription and api", then
"agreed" to after the Rust done right and before Windows.
Then (2026-11-12, the dev chat, the maintainer remote): Claude stays on its own `claude` binary when ACP comes.
Only the other providers go through ACP. Was: Claude through claude-agent-acp. Why: Anthropic's page, read
2026-11-10, allows a subscription only in the unmodified Claude Code binary, and tells Agent SDK users to use an API
key. The adapter wraps the SDK. This changes back once Anthropic allows the SDK path for a subscription in writing.
The cost is two session layers side by side until then. Nothing of it starts before the switch, so the maintainer
may undo it with a word.
Why: the maintainer, 2026-10-30: "let's not rush here with too many goals at once, I want a good rust backend, we
still need to make sure it's best possible code, most performant and optimized, and leak free", "it was meant for
later and to be done right", "the rust done right is later as well as windows, but before windows".

Why: the maintainer, 2026-10-29: "no not macos only, I want it to work on windows and linux as well, my main machine
is windows, and rust is cross-platform, so I want to take advantage of that". It replaces "pr-watch is macOS-only"
(the desktop app's entry) and the window part of "PR Watch moves to Rust one piece at a time".
