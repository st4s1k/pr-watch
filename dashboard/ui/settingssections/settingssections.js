// ---------- Settings' sections, most used first (Advanced apart, last): [id, name, what it is for] ----------
const SECTIONS = [
  ["general", "General", "Your name on this page, and how it looks."],
  ["github", "GitHub", "Your GitHub host and login, and whether PR Watch can read each repo."],
  ["checking", "Checking", "How often pr-watch looks at GitHub, and when it tells you."],
  ["automation", "Automation", "What PR Watch does by itself, in the order it happens. Turn off a step to do it by hand. The same switches show on My tickets and My PRs."],
  ["reviews", "Reviews", "What a review may do, its limits, and the model per kind of session."],
  ["usage", "Usage", "How much of your Claude plan PR Watch uses. Your own sessions are never held."],
  ["mine", "My PRs", "How Merge merges your PRs."],
  ["tickets", "Tickets", "Your instructions, the Jira moves, testing statuses and how many sessions work at once."],
  ["repos", "Repos & rules", "The repos you watch, the ones reviews read for decisions and contracts, and what a review may do per repo or author."],
  ["jira", "Jira", "Where Claude reads your Jira tickets and keeps its notes on them."],
  ["updates", "Updates", "How new releases of PR Watch come in."],
  ["claude", "Claude Code", "What a Claude session you open yourself gets from pr-watch."],
  ["phone", "Phone", "Your PRs and their buttons on your phone, on the same Wi-Fi."],
  ["advanced", "Advanced", "Nobody needs these day to day."],
];
