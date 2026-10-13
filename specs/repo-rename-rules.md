# Renaming a repo renames it in the rules at once, and its rules follow it

The maintainer (2026-10-06): "also changing the alias of a repo doesn't change it instantly in the list for rules".

## Seen

Each rule's repo dropdown is filled once when Settings opens (`ruleLine(rule, repos)`); editing a repo's short name
(`data-r="name"`) never reaches it. Rules store the repo's short name (`rules[].repo`), and `prwatch.rule_repo()`
matches the short name, owner/repo or host/owner/repo: after a rename, a rule saved with the old short name no longer
matches, without a word.

## Now

- Typing a repo's new short name renames it in every rule's dropdown at once, and a rule that pointed at it keeps
  pointing at it (its selection follows).
- Save writes those rules with the new short name.
- A repo removed: its rules show "<old name> (no longer watched)" as today, in red, until removed or repointed.

## Tests

Plain function: a rename maps rules from the old name to the new. One page test: rename auth to auth2: the rule's
dropdown reads auth2 at once; Save writes `rules[].repo` "auth2"; the rule still applies (pr_settings) after the save.
