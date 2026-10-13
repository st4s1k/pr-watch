# Settings: Save within reach, also from "Discard changes?"

The maintainer: "when I click outside the settings popup I want to see a save button as well, cause it's a long
settings popup, kind of a UX problem, to scroll down to the bottom and save". Today leaving Settings with changes
asks "Discard changes? Your edits in Settings are not saved." with Keep editing / Discard (dashboard/index.html
~2273), and Save sits at the bottom of the long sheet (shown only after a change).

- The leave question offers **Save** too: "Save changes?" with Save (primary: runs the same Save as the sheet's,
  with its checks; a problem keeps the sheet open, the cursor in the first field to fix, as Save does), Discard,
  Keep editing. Escape = Keep editing. The same for closing with ✕, Escape, clicking outside, and the app's window
  close / Settings… / Update to … paths that ask today.
- While there are changes, Save (and Undo last save when shown) sits in a bar pinned to the bottom of the sheet,
  visible at any scroll position ("2 changes · Save"), not only at the end of the sheet. The bar is hidden when
  there is nothing to save (DECISIONS: Save shows only after a change).
- The preset editor's "Discard changes?" (~2633) gets the same Save choice.
- Tests: change a field, click outside → the dialog has Save / Discard / Keep editing; Save saves and closes; a
  field with a problem keeps it open with the field focused; the pinned bar is visible with the sheet scrolled to
  the top; no bar without changes; every theme, phone width.
