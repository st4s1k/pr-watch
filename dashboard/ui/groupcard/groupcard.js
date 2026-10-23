// ---------- A running ticket's group on My PRs as a card: its words, its steps, its rows ----------
// The maintainer, 2026-10-16: "My PRs should be grouped by ticket" (mockups/ticket-card4). A group whose PR Watch session
// runs (ui/ticketgroups/ passes it: info.running and info.card, bin/tickets/card.py's words) is one card on the band's
// surface: the title line with "My tickets" (ui/tabjump/, a jump to its row; when the tab lists the ticket) after the key and the card's word at the right ("Waits for you" amber; none while it works), the repo,
// the count of its PRs and "fully automatic", the state sentence and whose move it is, then the Read-Plan-Build-Test-PR
// rail (each step's words under its dot; only with no PR yet), then its rows, each name a small heading over the content:
// In its window (Claude Code's question, answered there), the PRs' cards (a story's, under its subtask lines, no label),
// Plan (its criteria; with no PR yet), and the buttons: Chat (the placeholder ui/ticketchat/ fills; it opens the chat
// beside the card, ui/sidechat/), Open terminal (on the Mac, while it runs) and Stop. Stop is the page's to send, after it asks: bind() hands it the ticket's key. The key's
// link opens Jira, there is no other. The page's esc and ask.
const groupCard = (() => {
  const rail = steps => !steps || !steps.length ? "" : `<ol class="tgrail">${steps.map(s =>
    `<li class="${s.state === "done" ? "done" : s.state ? "now " + s.state : ""}"><i></i>${esc(s.name)}<small>${esc(s.words || "")}</small></li>`).join("")}</ol>`;

  const row = (name, inner) => `<div class="tgrow"><b>${name}</b><div>${inner}</div></div>`;

  // the plan's criteria of a session with no PR yet, each with its status
  function plan(c) {
    const list = c.criteria || [];
    if (!list.length) return c.empty ? row("Plan", `<span class="tgdim">${esc(c.empty)}</span>`) : "";
    return row("Plan", list.map((one, n) => `<div>${n + 1}. ${esc(one.text)}${one.status ? ` <span class="tgdim">· ${esc(one.status)}</span>` : ""}</div>`).join(""));
  }

  // the ticket session's buttons and question, also on a one-PR ticket's card (ui/minecard/); cls: the button's class
  const terminal = (key, cls) => `<button class="${cls}" data-term="${esc(key)}" data-ticket="${esc(key)}" data-title="${esc(key)}: PR Watch's session on it"
    title="Its session's window in a terminal here">Open terminal</button>`;
  const stop = (key, cls) => `<button class="${cls}" data-tgstop="${esc(key)}" title="Ends the ticket's session; its branch and plan stay">Stop</button>`;
  const asked = c => `${esc(c.dialog.text)} <span class="tgdim">Answer it in its window.</span>`;

  const chat = (key, running) => `<button class="linkbtn cbchat" data-chatkey="${esc(key)}"${running ? ' data-running="1"' : ""} hidden></button>`;
  const buttons = (c, key, local) => `<div class="tgbot">${chat(key, true)}${local && c.term ? terminal(key, "small") : ""}${c.stop ? stop(key, "small tgstop") : ""}</div>`;

  // g: the group ({key, xs}); info: its ticket's group (bin/tickets/groups.py); p: {say: the state sentence, prs: the
  // PRs' cards, count: "2 PRs", jira: its link, local: the page runs on the Mac}. With PRs (a story) its subtask lines
  // and their cards are the card; without, the rail and the plan
  function html(g, info, p) {
    const c = info.card, key = g.key, repo = (c.repo || {}).name, prs = g.xs.length > 0;
    const title = info.title ? `<b>[${esc(key)}] ${esc(info.title)}</b>` : `<b>${esc(key)}</b>`;
    const meta = `${repo ? `<b>${esc(repo)}</b> · ` : ""}<span class="tgcount">${p.count}</span>${(c.prs || {}).full ? " · fully automatic" : ""}`;
    return `<section class="tgroup tgcard" id="ticket-${esc(key)}" data-ticket="${esc(key)}"><div class="tghead"><div class="tgtitle">${title}${p.jira}${info.listed ? `<a class="small tabjump tgjump" href="#my-tickets/${esc(key)}">My tickets</a>` : ""}${
      c.word ? `<span class="tgword ${esc(c.tone || "")}">${esc(c.word)}</span>` : ""}</div><div class="tgmeta">${meta}</div>${p.say}</div>${prs ? "" : rail(c.steps)}${
      c.dialog ? row("In its window", asked(c)) : ""}${
      prs ? `<div class="tgprs-in">${p.prs}</div>` : ""}${
      prs ? "" : plan(c)}${buttons(c, key, p.local)}</section>`;
  }

  const bind = (root, onStop) => root.querySelectorAll("[data-tgstop]").forEach(button => {   // Stop asks first, as a review's does
    button.onclick = async () => {
      const key = button.dataset.tgstop;
      const choice = await ask({title: `Stop the session on ${key}?`, sub: "Its session ends. Its PRs stay open.",
        buttons: [{label: "Cancel", value: "cancel"}, {label: "Stop", value: "stop", danger: true}], focus: "cancel"});
      if (choice !== "stop") return;
      button.disabled = true; onStop(key);
    };
  });

  return {html, bind, terminal, stop, asked, chat};
})();
