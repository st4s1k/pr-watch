Queue item (WORK.md): **Times in minutes and hours, with presets.** The maintainer: "not very user friendly to make the user calculate minutes/hours to seconds in their head", and "wish to see presets in settings where 60 s is set as well".

Approved mockup (keep to it): each time field shows a row of preset buttons like the header's interval group (same look: one joined group, the chosen one filled), then "or", a small number field and a unit select.
- Check every (Settings, the setup page's interval, the team preset editor's interval): presets Manual (the hand icon, same as the header), 1m, 5m, 15m, 30m, 1h; "or" number + unit (min / h).
- Update check every (Settings): presets Off, 5m, 30m, 1h, 6h, 1 day; "or" number + unit (min / h).
- A value that matches a preset lights that preset; any other value shows in the number field with the unit that makes it a whole number (7200 -> 2 h; 90 -> 1.5 min is not whole, so allow decimals in min, e.g. 1.5 min, or show 90 s? Decide: allow min and h with up to one decimal; seconds that are no whole tenth of a minute are shown in min rounded to 0.1 with the exact seconds in the tooltip).
- The minimum rule says it in the unit people think in: "At least 5 min" (update check), "At least 30 s"-> say "At least 0.5 min" is odd: for Check every say "At least 30 seconds, or Manual". Reuse the rules the page already gets from the server (the Settings item before this one made the page read the server's rules; do not add a second copy).
- config.json keeps seconds, exactly as today; empty still means its default (the default preset lights up, e.g. 6h for updates).
- The field's help text starts with what it gives, plain words (DECISIONS: every option says what it gives first).
- Works with the keyboard: the preset group is one tab stop with arrow keys (like the header's), the number and unit fields after it.

Tests (test_pages with tests/browser.py): each preset writes the right seconds on Save; 7200 opens as "2 h" with no preset lit; 21600 lights 6h; an empty key lights the default; typing 0.5 min in Update check shows "At least 5 min" live and blocks Save; setup page and preset editor save seconds too; the header presets and the Settings presets stay in step after a save.
Changelog title: "### Times in minutes and hours, with presets".

Also (the maintainer, on the setup's Options step: "this is confusing, as if checks is for automatic updates"): the setup's "Check every (s)" sits right under "Install updates automatically", so it reads as the update check. Name it "Check PRs every" everywhere (setup, Settings, preset editor), move it to the top of the setup's Options step (it is the watcher's pulse, next to the Stale-main guard and notifications), and keep the update check's own field, where one shows, directly under the auto-update switch and named "Look for updates every". Each field's first line says what it checks.
