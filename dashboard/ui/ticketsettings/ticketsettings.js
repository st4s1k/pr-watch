// ---------- Settings › Tickets: its rows of the page's FIELDS table, and Your instructions at its top ----------
// FIELDS: In Progress when it starts, Ask for reviewers, Testing statuses and Sessions at once ([key, label, kind, help, section]), checked
// as you type and by Save with the rules bin/tickets/flow.py sends; mount(form, local): Your instructions (ui/instructions/) at the section's top
// and Start in my session (ui/mysession/) at its end, each time Settings draws its form (local: the page runs on the
// Mac, where they change).
const ticketSettings = (() => {
  const FIELDS = [
    ["tickets.in_progress_at_start", "In Progress when it starts", "checkbox", "PR Watch moves a ticket from To Do to In Progress in Jira once its session on it starts, at the next check. Your team then sees it taken. Only from To Do, once per start. Off: PR Watch never moves a ticket. Default on.", "tickets"],
    ["tickets.ask_reviewers", "Ask for reviewers", "checkbox", "Once Ready marks a PR ready for review and GitHub asked nobody (no code owners), PR Watch asks one person who reviewed the repo's PRs merged in the last 30 days. They take turns, so the next PR asks the next one. Never a bot or you. Off: nobody is asked. Default on.", "tickets"],
    ["tickets.testing_statuses", "Testing statuses", "text", "A ticket of yours in testing stays yours, whoever tests it. A status with test or QA in its name counts. Name others here, split by commas. Default none.", "tickets"],
    ["tickets.at_once", "Sessions at once", "number", "How many of PR Watch's sessions on your tickets may plan or build at the same time, 1 to 4. The others wait their turn on My tickets: Queued · 1st, Queued · 2nd. Each one uses your Claude plan. Default 1.", "tickets"],
  ];
  const mount = (form, local) => {
    const section = form.querySelector("#sec_tickets");
    instructionsList.mount(section, local);
    mySessionPick.mount(section, local);
  };
  return {FIELDS, mount};
})();
