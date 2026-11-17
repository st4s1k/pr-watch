---
name: beta-updates-each-version-is-a-beta-until-its-full
date: 2026-10-06
section: product
state: in force
---

# Beta updates: each version is a beta until its full tests pass, and an install takes betas only when it opts in.

`⚙` Settings › Updates › Beta updates (`update_beta`), off by default. Off: an update takes only full releases,
in the app (its release list) and in a git checkout alike. A checkout takes only a tag the list shows as a published
full release. So one whose release is a pre-release, a draft or not made yet (bin/release.sh pushes the tag first)
waits. A list that cannot be read now keeps the last look's marks. With none ever read (a remote that is no GitHub
repo, a list with no release), every tag counts, as before. When the list's newest 30 are all betas, GitHub's Latest
(which --promote sets) is read too. Betas only is "up to date", never "No release to update to yet". On: the
pre-releases too, named "beta" next to their version in Update, its dialog and What's new ("v1.79.0 beta"). Nothing
goes back to an older version, and a beta promoted after it was installed brings nothing new.
`bin/release.sh --prerelease` publishes a beta; `--promote vX.Y.Z` makes it a full release (and GitHub's latest) in
one call, never sent twice. The runner publishes each version as a beta and the tests job promotes it when its full
suite passes (the tools, after this shipped).
Why: the maintainer (2026-10-06), on releases reaching every install untested since the runner ships without waiting
for the tests: "Many apps have Dev build or Nightly, or Beta, like steam, firefox, some playstore apps, something in
that manner yes would be nice, off by default, but allowed to opt in".
