# My PRs: send findings to the development session

The maintainer (2026-10-01): "can this open channel skill be utilized in a useful way for My PRs? to open channels to
the development sessions?", then yes to the idea below, "mock it up first".

Status: idea accepted, look not settled. Next step: one mockup sheet (below), then the maintainer picks; queue it as
an M feature only after that.

## The idea

Today a private review's findings go to a development session by hand: Copy as prompt, paste, wait, push, the
review runs again. A channel (the open-channel skill's chat-log file, its registry
`<tickets_dir>/_channels/REGISTRY.txt`) closes that loop without copying:

1. A **Send to session** button on a My PRs card with open findings (next to Copy as prompt). pr-watch writes the
   open findings into a channel file for that PR, in the skill's chat-log shape (participants: `pr-watch`, and the
   repo's short name for the development session), registers it under a short name (`billing-65`), and shows the
   join line `/open-channel join billing-65` with a copy button. The maintainer types it once in the Claude session
   working on that branch.
2. The development session reads the findings, fixes them, commits, pushes, and replies "pushed 3d1f0a2".
3. pr-watch sees the push (it already reviews again after a push), runs the private review, and appends the result to
   the same channel: fixed, new, or "nothing outstanding".
4. The loop repeats until nothing is left. pr-watch closes the channel (the skill's close order: a close message,
   then the file and its registry line go) when the PR merges or closes, or when a review finds nothing outstanding.
5. While the review's own session is still open for questions, it joins as `reviewer`, so the development session can
   ask "why is this a problem?" and the session that found it answers.
6. A Rebase now that hits conflicts (item "My PRs rebase themselves when main moves") posts them to the same channel
   instead of only a red line on the card.

pr-watch's own messages are written by the app, not a model: fixed wording from the review file (findings with file,
line, problem, fix), so they cost no usage. The development session's work and a review per push cost usage as today.

## The mockup to make (one sheet, the format of specs/panel-accepted.png)

Numbered states side by side, a one-line caption each, real size (PNG at 144 dpi), Spring Night colours, the
dashboard's My PRs card as it is today:

1. A My PRs card with two findings: Send to session next to Copy as prompt.
2. Right after the press: a small box on the card, "Channel billing-65 · waiting for a session to join", the join
   line in a code box with a copy button.
3. Joined: "Session joined 22:31 · fixing 2 findings", and Open channel (the log shown in a dialog on the dashboard,
   never a file to open by hand).
4. The channel log in that dialog: pr-watch → billing (the findings); billing → pr-watch ("pushed 3d1f0a2: fixed
   both"); pr-watch → billing (the review at 3d1f0a2: 2 fixed, 1 new); a question from billing and the reviewer's
   answer.
5. The menu-bar panel's my PRs list (the accepted panel): Send to session as a row's hover action, an "in channel"
   state on a row.
6. Done: "Nothing outstanding · channel closed at 22:58".

Then ask the maintainer to pick or change, before any build.
