# Settings: a wrong field turns only itself red, and its red goes the moment it is fixed

The maintainer (2026-10-06): "also when I mess up a field in settings, everything (many fields) become red, and when
I fix it, red doesn't go away until I save".

## Seen in the code (dashboard/index.html)

- Simple fields (`data-key`) are checked as you type (`broken()` → `markField()`): they clear at once.
- The Rules block (`#rulesField`, its `e_rules` line: rules and groups) and any field the server marked after a Save
  are not checked again as you type: their red, the section's red dot in the sidebar and "Not saved: N fields need
  fixing" stay until the next Save.
- First step: reproduce "many fields red" from one mistake (a time under its minimum, a repo's short name, a rule's
  author or group, a group's login) and find which mark spreads (a whole section, every repo row, the Rules block for
  a group's error).

## Now

- One mistake marks one field (or one rule row, one group, one repo row), with its rule under it; never a section.
- Each mark is checked again as you type, by the same rule Save applies (DECISIONS "Settings shows Save only after a
  change, and checks each field as you type with the rules Save applies"; the rules live once in bin/setup.py RULES:
  the page gets them with the config). A check only the server can do (e.g. a group that does not exist) is checked
  again on the page with the same rule, or the mark clears on any edit of that field and comes back only from Save.
- The sidebar's red dot and the "Not saved" line follow at once.

## Tests

Plain functions where they can: each rule's check of a rule row, a group and a repo row. One page test: break a time
field, a rule's group and a repo's name: exactly those three are red; fix each: its red, the dot and the line go at
once, with no Save.
