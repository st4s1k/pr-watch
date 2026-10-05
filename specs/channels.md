# open-channel ships with pr-watch

The maintainer (2026-10-01): "if it will be a part of this app it should be a part of the repo", then "yes, queue it".
Today the skill is a folder of its own at `~/.claude/skills/open-channel` (not a link; other sessions edit it, last on
2026-10-01), and its registry is `~/Workspace/tickets/_channels/REGISTRY.md` (only the header row now).

- **The skill goes in the repo**, `skills/open-channel/`, and installs like pr-review and the others: a copy in
  `<state_dir>/skills/open-channel`, linked from `~/.claude/skills/open-channel`, merged on update (see DECISIONS,
  "The installed skills are your copy"). Start from the installed folder as it is at build time (bring in other
  sessions' edits first), and on this Mac the existing folder becomes your copy: nothing in it is lost.
- **Neutral:** no company or personal strings (the strings check). The repo map (`platform` → a folder) comes from
  the config: the watched repos' `folder`, else `~/Workspace/<name>`; the examples use neutral names (api, web);
  the maintainer's quotes become plain rules.
- **The registry and the channels without a ticket live in pr-watch's folder:** `<state_dir>/channels/REGISTRY.md`
  and `<state_dir>/channels/CHANNEL-…md`. A channel with a ticket stays in its ticket folder; its registry row holds
  its path. The skill finds both folders through `config.sh` (`state_dir`, `tickets_dir`). An old
  `<tickets_dir>/_channels/` is moved over once (its rows, its files), then removed when empty.
- The setup's skill list says what it gives, first, in plain words ("two Claude sessions in different repos talk
  through one shared file"), in `SKILL_WHY`.
- Tests: installed and linked like the others, the strings check passes on it, the old `_channels` move.
- Add the decision to DECISIONS.md in the same commit: "open-channel ships with pr-watch; its registry is in the
  state folder", with the maintainer's words above as its why. An uninstall that does not keep your settings removes
  the channels with the state folder: say so in the uninstall dialog's list only if that list names folders.
