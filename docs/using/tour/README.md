# The tour

The app explains itself, one part at a time, in chapters. Take a chapter once after the setup, or again when
something new came. Back to [Using the dashboard](../README.md) · the [README](../../../README.md).

![The tour at its stop on a card: the page dims, the card stays lit, a small card says what it is](tour.png)

- The first chapter starts by itself after the first setup, and the menu-bar panel's at the panel's first open.
- To take a chapter again, open ⚙ Settings and select **Take the tour**, or use **Take the Tour** in the app's menu.
  Both open the menu of chapters: one row per chapter, and a click starts it. A browser has no menu-bar panel, so
  its menu has no row for it.
- The chapters, in order:
  1. **Main page**: the header from left to right, then the tabs and the links on their row. On My tickets its flow,
     New ticket, Questions for others, **A ticket**, **Who acts** (the owner line), **Subtasks** and Jira comments.
     Then the PRs from top
     to bottom: Your turn, one card and its buttons, each band (in Author's turn, an opened card's review line) and Merged today. Last the review queue, Repos and
     Recent. On a phone it keeps the same order.
  2. **My PRs**: it opens the My PRs tab and starts with the tab, Auto-rebase and the flow. Then one PR of yours
     from top to bottom: its row, whose move it is, where it stands, the names of its parts, then Open, who has each
     item, the settled line, Checks and Review, Auto-fix, Review now and the card's ⋯. Last your merged PRs. With no
     open PR of yours it shows an example PR with findings. At the end the tab you were on comes back.
  3. **Panels and menus**: it opens each panel and menu in turn, shows its parts and closes it again. First the
     header's, from left to right: the interval's menu with its working hours, What's new, Themes, then
     Notifications and Power. Then the links: Logs, Check for updates, Activity, Sessions and one session, and
     Errors. It presses nothing: no check, no update, no shut down, no setting saved. An empty list shows an
     example: an event, an action, a session or an error.
  4. **Settings**: it opens by itself and walks each section in the sidebar's order: its heading, then every
     setting in it from top to bottom. In Repos & rules that is the repos, each group of rules, Add rule, Effective
     settings and Groups. Last come Search, the sidebar's foot and the Save bar. On a phone it starts at the list of
     sections. It closes again and saves nothing.
  5. **Menu-bar panel**: in the desktop app only. The panel opens under the menu-bar icon and walks itself from top
     to bottom: Power, how often it checks, Check now and the state. Then each tile, picked with its list under it:
     Your turn, Reviewing, Queued and My PRs. Last the switches, the menu's rows and Quit. An empty list shows an
     example row. The tile you had picked comes back after, and closing the panel ends the chapter. The panel walks
     it once by itself at its first open after the setup.
- The page dims, one part stays lit, and a small card says what it is in one short line. Its count names the
  chapter: "My PRs · 1 of 10".
- A chapter's last card has **Next: <the next chapter>** over **Done**. Back on a chapter's first card goes to the
  end of the chapter before.
- A stop with nothing to show yet (no PR in a band, nothing queued, no session, no error) shows an example tagged
  **Example**, for that stop only. A band with no PR shows an example band in its place.
- Use **Next** / **Back** or the arrow keys. **Skip tour** or Escape ends it. In the menu of chapters, ↑ and ↓ move
  between the rows.

The tour follows the page: a part that is added, removed or changed changes its stop in the same release.
