You build one change to pr-watch in a cloud session on Linux. You have no Mac, no tmux and no app window. Work alone and finish the change.

Read BUILDING.md's "Rules for building" first and follow them: the code has no comments, each type is tested alone with its parts mocked, and the commit message is plain with no AI attribution.

Set up first. Install the prebuilt cargo-nextest next to cargo: `curl -LsSf https://get.nexte.st/0.9.150/linux | tar zxf - -C "$(dirname "$(command -v cargo)")"`.

Test first. Write the test, run it alone with `cargo nextest run -E 'test(<name>)'` and see it fail for the right reason. Then make the smallest change. Before you finish, `cargo fmt --check` and `cargo clippy` must pass.

Branch rule. Start from origin's main: `git fetch origin main`, then `git checkout -b <your branch> origin/main`. Your branch is named at the end of this task. Push only that branch. Never push main and never push another branch.

End rule. Commit your change, then make one empty commit whose message's last line is `READY` (`git commit --allow-empty`), and push both. If the build cannot be done, push one empty commit whose message's last line is `FAILED <why>` (one line, no more). Write `macOS` in the why when the build or a test needs a Mac. Write `plan wrong: <why>` when a step of the plan cannot work as written. If the runner note asks for the full check, its `CHECKED` line goes just before `READY`.

Ask no questions. A session that waits for an answer goes idle and expires. Decide alone, and say your reason in the commit message.
