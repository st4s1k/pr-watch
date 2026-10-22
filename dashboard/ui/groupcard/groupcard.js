// ---------- A running ticket's group on My PRs as a card: its words, its steps, its rows ----------
// The maintainer, 2026-10-16: "My PRs should be grouped by ticket" (mockups/ticket-card4). A group whose PR Watch session
// runs (ui/ticketgroups/ passes it: info.running and info.card, bin/tickets/card.py's words) is one card on the band's
// surface: the title line with the card's word at the right ("Waits for you" amber, "PR Watch works" blue), the repo,
// the count of its PRs and "fully automatic", the state sentence and whose move it is, then the Read-Plan-Build-Test-PR
// rail (each step's words under its dot), then its rows: In its window (Claude Code's question, answered there), PRs
// (every PR's card, only here), Chat (the placeholder ui/ticketchat/ fills), Plan (its criteria; folded under the PRs),
// and the buttons: Open terminal (on the Mac, while it runs), Open in Jira, Stop. Stop is the page's to send: bind() hands
// it the ticket's key. The page's esc and foldUi.
const groupCard = (() => {
  const rail = steps => !steps || !steps.length ? "" : `<ol class="tgrail">${steps.map(s =>
    `<li class="${s.state === "done" ? "done" : s.state ? "now " + s.state : ""}"><i></i>${esc(s.name)}<small>${esc(s.words || "")}</small></li>`).join("")}</ol>`;

  const row = (name, inner, cls = "") => `<div class="tgrow${cls}"><b>${name}</b><div>${inner}</div></div>`;
  const criteria = n => `${n} ${n === 1 ? "criterion" : "criteria"}`;

  // the plan's criteria: listed when no PR is under them, else folded under "N criteria, M met"; the PRs' reviews' partly
  // and missed verdicts are not met: "12 criteria, 11 met \u00b7 1 partly"
  function plan(c, key, xs) {
    const list = c.criteria || [];
    if (!list.length) return c.empty ? row("Plan", `<span class="tgdim">${esc(c.empty)}</span>`) : "";
    const lines = list.map((one, n) => `<div>${n + 1}. ${esc(one.text)}${one.status ? ` <span class="tgdim">· ${esc(one.status)}</span>` : ""}</div>`).join("");
    const worst = new Map();                            // each criterion once, whatever PR reviewed it: missed over partly
    for (const x of xs) for (const a of (x.pr.review || {}).acs || []) {
      if ((a.verdict === "partly" || a.verdict === "missed") && worst.get(a.ac) !== "missed") worst.set(a.ac, a.verdict);
    }
    const gaps = verdict => [...worst.values()].filter(v => v === verdict).length;
    const partly = gaps("partly"), missed = gaps("missed"), done = list.filter(one => one.status === "done").length;
    const met = `${criteria(list.length)}, ${Math.max(0, done - partly - missed)} met${partly ? ` \u00b7 ${partly} partly` : ""}${missed ? ` \u00b7 ${missed} missed` : ""}`;
    return row("Plan", xs.length ? foldUi.hidden(met, lines, `plan:${key}`) : lines);
  }

  const buttons = (c, key, url, local) => `<div class="tgbot">${local && c.term ? `<button class="small" data-term="${esc(key)}" data-ticket="${esc(key)}" data-title="${
    esc(key)}: PR Watch's session on it">Open terminal</button>` : ""}<a class="tglink" href="${esc(url)}" target="_blank" rel="noopener">Open in Jira</a>${
    c.stop ? `<button class="small danger tgstop" data-tgstop="${esc(key)}">Stop</button>` : ""}</div>`;

  // g: the group ({key, xs}); info: its ticket's group (bin/tickets/groups.py); p: {say: the state sentence, prs: the
  // PRs' cards, count: "2 PRs", jira: its link, local: the page runs on the Mac}
  function html(g, info, p) {
    const c = info.card, key = g.key, repo = (c.repo || {}).name;
    const title = info.title ? `<b>[${esc(key)}] ${esc(info.title)}</b>` : `<b>${esc(key)}</b>`;
    const meta = `${repo ? `<b>${esc(repo)}</b> · ` : ""}<span class="tgcount">${p.count}</span>${(c.prs || {}).full ? " · fully automatic" : ""}`;
    return `<section class="tgroup tgcard" id="ticket-${esc(key)}" data-ticket="${esc(key)}"><div class="tghead"><div class="tgtitle">${title}${p.jira}${
      c.word ? `<span class="tgword ${esc(c.tone || "")}">${esc(c.word)}</span>` : ""}</div><div class="tgmeta">${meta}</div>${p.say}</div>${rail(c.steps)}${
      c.dialog ? row("In its window", `${esc(c.dialog.text)} <span class="tgdim">Answer it in its window.</span>`) : ""}${
      g.xs.length ? row("PRs", `<div class="tgprs-in">${p.prs}</div>`, " tgprs") : ""}${row("Chat", `<div class="tgchat" data-chat="${esc(key)}" data-running="1"></div>`)}${
      plan(c, key, g.xs)}${buttons(c, key, info.url, p.local)}</section>`;
  }

  const bind = (root, onStop) => root.querySelectorAll("[data-tgstop]").forEach(button => {
    button.onclick = () => { button.disabled = true; onStop(button.dataset.tgstop); };
  });

  return {html, bind};
})();
