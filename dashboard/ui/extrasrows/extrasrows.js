// ---------- Setup › Extras: the ticket-workflow skill, the ticket board and "How it works ›" ----------
// The maintainer (2026-10-13): "add ticket-workflow and ticket-board, sanitized, as optional skills plugins to
// enable/install in PR Watch" (mockups/optional-plugins). Two rows, off by default, between "Install the review skills"
// and "Show waiting PRs": the skill (a copy you edit, its TEAM.md yours) and the board (a Claude Code plugin; its switch
// turns the skill's on too; linked from a developer's copy it shows on and cannot be turned off here). Each skill row
// has "How it works ›" (ui/skillhow/); the review skills' row has a pick of its skills beside it. The board's row shows
// a small picture of its pane (a data address: the page's policy allows no other image), a click on it opens it full size. The setup page keeps the answers; this draws and wires.
const extrasRows = (() => {
  let picture = null;                                    // the board's picture, asked for once
  const board = S => (S.extras || {}).ticketBoard || "off";
  const how = name => `<button class="linkbtn optlink" data-how="${esc(name)}">How it works ›</button>`;

  // the answers a setup starts with: what is installed already
  const start = S => ({ticketWorkflow: !!(S.extras || {}).ticketWorkflow, ticketBoard: board(S) !== "off"});
  const sent = a => ({ticketWorkflow: a.ticketWorkflow, ticketBoard: a.ticketBoard});
  const summary = a => [a.ticketWorkflow ? "ticket-workflow" : "", a.ticketBoard ? "ticket board" : ""];

  function skills(S) {                                  // under the review skills' row: its skills' pick and the link
    const names = Object.keys(S.skills || {});
    return names.length ? `<span class="howrow">${dropdown.box(dropdown.pairs(names.map(n => [n, n])), names.includes("pr-review") ? "pr-review" : names[0],
      'id="skillPick" aria-label="Skill"', "plain")}${how(names.includes("pr-review") ? "pr-review" : names[0]).replace("<button", '<button id="skillHow"')}</span>` : "";
  }

  function rows(a, S) {
    const linked = board(S) === "linked";
    return `<div class="opt"><label class="switch"><input type="checkbox" id="oTicketWorkflow" ${a.ticketWorkflow ? "checked" : ""}><span class="track"></span></label>
      <div class="text"><b>Install the ticket-workflow skill</b>
        <span class="why">Claude takes a Jira ticket from plan to merge in your own session.</span>
        <span class="detail">Installed like the review skills. Your team's details go in its TEAM.md, which updates never touch. Needs Jira, below.</span>
        ${how("ticket-workflow")}</div></div>
      <div class="opt"><label class="switch"><input type="checkbox" id="oTicketBoard" ${a.ticketBoard ? "checked" : ""}${linked ? " disabled" : ""}><span class="track"></span></label>
        <div class="text"><b>Install the ticket board</b>
          <span class="why">A Claude Code pane with your stories, their PRs and checks. Start runs ticket-workflow on one.</span>
          <span class="detail">${linked ? "Linked from your copy: it is installed from your own folder, and this switch leaves it alone." : "A Claude Code plugin; off removes it. Installs ticket-workflow too."}</span>
          <button class="preview" id="boardPreview" hidden aria-label="The ticket board, full size"><img alt="The ticket board's pane"></button>
          ${how("ticketboard")}</div></div>`;
  }

  // draws again when a switch moves another: the board needs the skill
  async function wire(a, redraw, get) {
    $("oTicketWorkflow").onchange = e => { a.ticketWorkflow = e.target.checked; if (!a.ticketWorkflow) a.ticketBoard = false; redraw(); };
    $("oTicketBoard").onchange = e => { a.ticketBoard = e.target.checked; if (a.ticketBoard) a.ticketWorkflow = true; redraw(); };
    document.querySelectorAll("[data-how]").forEach(b => b.onclick = () => skillHow.open(b.dataset.how));
    const pick = $("skillPick");
    if (pick) pick.addEventListener("change", () => { $("skillHow").dataset.how = pick.value; });
    picture = picture || await get("/api/setup/board-preview");
    const shot = $("boardPreview");   // a data address: the page loads no other image
    if (!shot || !picture.src) return;
    shot.querySelector("img").src = picture.src; shot.hidden = false;
    shot.onclick = () => skillHow.picture("ticket board · preview", picture.src);
  }

  // the review skills' switch: on with automatic review (it reviews with them), or when some are linked already
  const anySkills = S => Object.values(S.skills || {}).some(Boolean);
  function missing(a, S) {                              // automatic review on, its skills neither linked nor to install
    const linked = Object.values(S.skills || {});
    return a.autoReview && !a.skills && !(linked.length && linked.every(Boolean));
  }

  return {start, sent, summary, skills, rows, wire, anySkills, missing};
})();
