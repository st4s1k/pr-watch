# "Default" in Settings says what it is: "Default (Opus 5.5)", "Default (high)"

The maintainer (2026-10-06), on Settings → Reviews' "Review with" and "Effort", both showing "Default": "I want to see
next to default in parenthesis what is the default".

## Now

- Every "Default" choice in Settings shows its value in parentheses, in the dropdown's closed and open state:
  "Default (Opus 5.5)", "Default (high)", as the rules' "default (on)" (item "Settings → Repos & rules: each rule
  reads as a sentence").
- Review with: the model Claude Code uses when no `--model` is given. Read, in order: `model` in
  `~/.claude/settings.json`, else the model the latest background session of pr-watch ran with (the `"model"` of its
  transcript's assistant messages, `~/.claude/projects/<folder>/<session>.jsonl`; seen 2026-10-06:
  `claude-opus-5-5`), shown by its name ("Opus 5.5"); none known yet: "Default (Claude Code's)".
- Effort: `effortLevel` in `~/.claude/settings.json` (seen: "high"), else the env `CLAUDE_CODE_EFFORT_LEVEL`, else
  "Default (Claude Code's)".
- Read by the server with the config (one small module: Claude Code's defaults; read only, never written), so the
  page says it at once; a change in Claude Code's settings shows at the next open of Settings.
- The item "Model and effort per kind of review" uses the same words in its rows.

## Tests

Plain functions: settings.json with a model, without one and a transcript's model, neither; effortLevel set, the env
set, neither; the model id to its name ("claude-opus-5-5" → "Opus 5.5", "claude-sonnet-5-5" → "Sonnet 5.5"). One page
test: the two dropdowns read "Default (Opus 5.5)" and "Default (high)" from a sandbox's files.
