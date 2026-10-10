// ---------- Settings › Tickets: its rows of the page's FIELDS table, and Your instructions at its top ----------
// FIELDS: My tickets' flow's two numbers ([key, label, kind, help, section]), checked as you type and by Save with
// the rules bin/tickets/flow.py sends; mount(form, local): Your instructions (ui/instructions/) at the section's top
// and Start in my session (ui/mysession/) at its end, each time Settings draws its form (local: the page runs on the
// Mac, where they change).
const ticketSettings = (() => {
  const FIELDS = [
    ["tickets.build_max_points", "Build by itself up to (points)", "number", "Build, the second switch at the top of My tickets, builds a plan by itself only for a ticket of up to this many points. A ticket with no points waits for your Build it. Default 3.", "tickets"],
    ["tickets.at_once", "Sessions at once", "number", "How many of PR Watch's sessions on your tickets may plan or build at the same time, 1 to 4. The others wait their turn on My tickets: Queued · 1st, Queued · 2nd. Each one uses your Claude plan. Default 1.", "tickets"],
  ];
  const mount = (form, local) => {
    const section = form.querySelector("#sec_tickets");
    instructionsList.mount(section, local);
    mySessionPick.mount(section, local);
  };
  return {FIELDS, mount};
})();
