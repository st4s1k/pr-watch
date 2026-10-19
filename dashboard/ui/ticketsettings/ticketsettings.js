// ---------- Settings › Tickets: its rows of the page's FIELDS table, and Your instructions at its top ----------
// FIELDS: Testing statuses and Sessions at once ([key, label, kind, help, section]; the flow's switches are in
// Settings › Automation, ui/automation/), checked as you type and by Save with the rules bin/tickets/flow.py sends; mount(form, local): Your instructions (ui/instructions/) at the section's top,
// Jira moves (ui/jiramoves/) under it and Start in my session (ui/mysession/) at its end, each time Settings draws its form (local: the page runs on the
// Mac, where they change).
const ticketSettings = (() => {
  const FIELDS = [
    ["tickets.testing_statuses", "Testing statuses", "text", "A ticket of yours in testing stays yours, whoever tests it. A status with test or QA in its name counts. Name others here, split by commas. Default none.", "tickets"],
    ["tickets.at_once", "Sessions at once", "number", "How many of PR Watch's sessions on your tickets may plan or build at the same time, 1 to 4. The others wait their turn on My tickets: Queued · 1st, Queued · 2nd. Each one uses your Claude plan. Default 1.", "tickets"],
  ];
  const mount = (form, local) => {
    const section = form.querySelector("#sec_tickets");
    instructionsList.mount(section, local);
    jiraMoves.mount(section);
    mySessionPick.mount(section, local);
  };
  return {FIELDS, mount};
})();
