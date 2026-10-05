# The rules' approval box says what it means, and only where it means something

The maintainer, looking at Settings → Rules (row: auth · dotnet · Comments only · You approve): "what does you approve
mean". The approval select (RULE_APPROVE in dashboard/index.html: "Approve: as above" / "Approves by itself" / "You
approve") sets auto_approve for the rule; on a Comments only or Not reviewed row it has no effect.

- Labels, short (the maintainer: "auto approve and manual approve is good enough", "no need to be verbose"): the
  options are "auto approve" / "manual approve" / "as above". Manual approve = pr-watch never approves; the PR waits
  under Ready for your approval with an Approve button (a hover line may say so). The global and per-repo switches
  use the same two words.
- The box shows only on rows whose level is Full review or "as above" (a level that can approve); on Comments only
  and Not reviewed rows it is hidden and its value is not saved (an old value there is dropped on save).
- No extra help text for it.
- Tests: the box hidden for Comments only / Not reviewed and shown for Full review; labels; save drops the value on a
  Comments only row.

## Also: a group's members as a list, not a comma-separated field
The maintainer: "I don't like comma separated, either new line separated or some nice add button with a list and X
next to the name to remove". Settings → Groups: the members are a plain list, one row per author: the login (the display name on
hover) and an × at the right that removes it (no pills: the maintainer: "don't want pills everywhere"); under the list a small input with autocomplete from the repos' recent PR authors
and a "+" button (no label text; the maintainer: "just add button, or a plus, no need to be verbose"): Enter or +
adds it (a login already there, or empty, is ignored; commas or spaces in a
paste split into several). Keyboard: Delete/Backspace on a focused row removes it. Same look in the setup page. config.json keeps the list of logins as today. Tests: add by Enter and by
the button, paste "a, b c" adds three, × removes, duplicates ignored, saved list; phone width fits the list.
