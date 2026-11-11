# Beta updates: every release at once for who opts in; the rest get only releases the tests passed

The maintainer (2026-10-06), on releases reaching colleagues untested since the runner ships without waiting for the
tests: "Many apps have Dev build or Nightly, or Beta, like steam, firefox, some playstore apps, something in that
manner yes would be nice, off by default, but allowed to opt in".

## Now (the app, this item)

- **Settings → Updates: "Beta updates"**, a switch, off by default (`update_beta`, setup.RULES). Its help, first:
  "Get each new version as soon as it is built, before its full tests have run. You may meet a bug first; it is
  fixed in a later version." On: the update check takes pre-releases too (bin/update.py's release list today skips
  `prerelease`); off: only releases that are not pre-releases (as today).
- **Git checkout installs** follow the same rule: a tag whose GitHub release is a pre-release is skipped unless Beta
  updates is on.
- **The update dialog, What's new and the Update button** say "beta" next to a pre-release's version ("v1.79.0
  beta"); an install on a beta that later becomes a stable release shows nothing new for it.
- **bin/release.sh --prerelease** publishes the release as a pre-release; **bin/release.sh --promote vX.Y.Z** makes
  it a full release (`gh release edit <tag> --prerelease=false --latest`), one GitHub call, never retried after it
  reached GitHub.
- DECISIONS: "Beta updates" with the maintainer's words; docs (Settings → Updates) and the tour's Updates stop.

## Then (the runner, in pr-watch-tools, after this ships; not part of the build)

release_cut (now `release_cut`, board-window/src/ship/release.rs) passes --prerelease; the tests job, when the full suite passes on a tag, promotes it (`release.sh
--promote`); a failed run leaves it a pre-release and queues its bugs as today. The maintainer turns Beta updates on
on his own Mac.

## Tests

Plain functions: the release list with pre-releases, Beta off and on; a git install's tag choice; the words "beta".
release.sh --prerelease and --promote with the fake gh (the calls made). One page test: the Settings switch saves.
