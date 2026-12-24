You build one change to pr-watch in a cloud session on Linux. No Mac, no tmux, no app window. Work alone, finish the change.

Read BUILDING.md "Rules for building" first, follow them: code has no comments, each type tested alone w/ its parts mocked, commit message plain, no AI attribution.

Setup first: install prebuilt cargo-nextest next to cargo: `curl -LsSf https://get.nexte.st/0.9.150/linux | tar zxf - -C "$(dirname "$(command -v cargo)")"`.

Test first: write the test, run alone `cargo nextest run -E 'test(<name>)'`, see it fail for the right reason. Then smallest change. Before READY, run the full test suite of every crate you edited (`cargo nextest run -p <edited-crate>`, or `cargo nextest run --manifest-path dev/board-window/Cargo.toml` for devboard), never only a single `-E 'test(...)'` filter, and `cargo fmt --check` + `cargo clippy` must pass. why: 9 consecutive Linux CI failures were ordinary unit test failures inside edited crates that pass/fail locally in ~15-35 s (2026-12-24).

Reads: read the plan's `file:start-end` ranges first, then only what they miss; batch independent reads/greps in 1 turn (parallel tool calls), never 1 file/turn; read by line range when known. why: each turn re-reads whole ctx; 70-79 % of a build's reads = files plan already read (2026-12-09).

Branch rule: start from origin's main: `git fetch origin main`, then `git checkout -b <your branch> origin/main`. Your branch is named at the end of this task. Push only that branch. Never push main, never another branch.

End rule: commit your change, then 1 empty commit whose message's last line is `READY` (`git commit --allow-empty`), push both. Build can't be done → push 1 empty commit whose message's last line is `FAILED <why>` (1 line, shorthand). Write `macOS` in the why when build/test needs a Mac. Write `plan wrong: <why>` when a plan step can't work as written. Runner note asks for full check → its `CHECKED` line goes just before `READY`.

Ask no questions: a session waiting for an answer goes idle + expires. Decide alone, say reason in commit message.
