// ---------- the tour's Settings chapter: the gear, which opens Settings (a page of its own, prw serve: /settings) ----------
// The maintainer (2026-10-09): "the settings tour doesn't cover everything". Settings moved to its own page, so the tour,
// which dims and lights this page, stops at the gear and says what is behind it: the sections as /settings lists them
// (src/sections.rs), and its foot. A new section of /settings needs its name in the first stop. ui/tourchapters/ takes
// this chapter as its fourth.
const tourSettingsChapter = {id: "settings", name: "Settings", stops: [
  {at: "#gearBtn", title: "Settings.", text: "Opens its own page: General, Checking, Reviews, Tickets, Jira, Phone and more. Find searches them."},
  {at: "#gearBtn", title: "Setup and Uninstall.", text: "The same page re-runs the setup, starts this tour and Uninstalls, which asks first."},
]};
