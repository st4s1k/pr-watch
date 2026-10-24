// ---------- Subtasks · N: the part of a story's opened card on My tickets that lists its subtasks ----------
// The maintainer, 2026-10-22: "it's confusing that my tickets title opens a panel and list of subtasks"
// (specs/ticket-redesign.md): a story's row opens its one card, and its subtasks are this part of it, never rows under
// the story. A head line, "6 closed, 1 not yours · 5 PRs merged", then
// one line per subtask: caret, key ↗ (the line's one link, to Jira), short title (the whole one on hover), its status
// (a dot and the kind's colour) and who acts (its owner line's label and words; "Nothing left" once it is closed).
// A click on a line opens its detail in place, the line and the detail one small surface: one sentence of where it
// is, then "My PRs" (ui/tabjump/) when it has a PR or its session runs and "Stages" when it has a step kept (its own map, ui/statemap/mapticket.js). The lines you opened stay open while the page stays loaded. A
// subtask with a Jira move asked of you opens once, with Move and Not now (onMove(subtask, yes)); you can close it. A line is a ui/foldpiece/ fold. A line says
// "· 2 comments" after its owner, and its detail ends with the subtask's own Comments spoiler (ui/jiracomments/);
// comments: the one read of the story's card (jiraComments.useComments).
// r: the story's row (bin/tickets/view.py's line: "subtasks", "onPrs", "card" with "merged"). A part of My tickets'
// plugin: ui/tickettab/ fetches it with ui/ticketcard/ (dashboard/pages.py's LATER).
const ticketSubs = (() => {
  const {html, render, useState} = htmPreact;
  const expanded = new Set();                           // the subtasks whose detail shows: kept while the page stays loaded
  const closed = s => s.tone === "done";
  const prs = n => `${n} ${n === 1 ? "PR" : "PRs"} merged`;
  const owner = n => n.kind === "theirs" ? `${n.text}'s` : n.label ? `${n.label} ${n.text}` : n.text;

  // "6 closed, 1 not yours · 5 PRs merged"
  const counts = (subs, merged) => [`${subs.filter(closed).length} closed` + (subs.some(s => s.theirs)
    ? `, ${subs.filter(s => s.theirs).length} not yours` : ""), merged > 0 && prs(merged)].filter(Boolean).join(" · ");

  // where a subtask is: its card's owner line when its session holds it, else the words of its row
  const sentence = s => s.card ? `${s.card.owner} ${s.card.say}` : s.now ? s.now.title || owner(s.now) : "No session on it.";
  const prsJump = s => {                                // "My PRs": to the PR's card when its row links to one, else to its ticket's
    const href = s.now && /^#my-prs\//.test(s.now.href || "") ? s.now.href : s.onPrs;
    return href && html`<a class="small tabjump" href=${href}>My PRs</a>`;
  };
  const jumps = s => { const prs = prsJump(s), steps = s.map && stateMap.link(s.key); return (prs || steps) && html`<div class="s2jump">${prs}${steps}</div>`; };

  const asked = s => s.jira && s.jira.ask;              // a Jira move asked of you on this subtask: its line opens once (autoOpened)
  const stuck = s => s.jira && s.jira.stuck;           // a Jira move with no path: its words are the line's owner, amber in the row
  const moves = (s, busy, onMove) => asked(s) && html`<div class="s2act"><button class="small primary" disabled=${busy}
    onClick=${() => onMove(s, true)}>Move</button><button class="small" disabled=${busy} onClick=${() => onMove(s, false)}>Not now</button></div>`;
  const comments = (got, key) => { const n = jiraComments.count(got, key); return n > 0 && html`<span class="s2cm"> · ${n} ${n === 1 ? "comment" : "comments"}</span>`; };
  const autoOpened = new Set();                         // the moves asked (key and point) whose line opened once: closed by you, it stays closed
  const line = (s, shown, toggle, busy, onMove, got) => {
    const who = asked(s) || stuck(s) ? `You: ${s.jira.text}` : s.now ? owner(s.now) : closed(s) ? "Nothing left" : "";
    const bar = html`<a class="tkey" href=${s.url} target="_blank" rel="noopener">${s.key}<span class="tgo"> ↗</span></a>
      <span class="s2t" title=${s.title}>${s.title}</span>
      <span class=${"s2st" + (s.tone ? " " + s.tone : "")}>${s.status}</span>
      <span class="s2nx" title=${who}>${who}${comments(got, s.key)}</span>`;
    return html`<${foldPiece.Fold} key=${s.key} open=${shown} onToggle=${toggle} bar=${bar} cls="s2one" bodyCls="s2d"
      barProps=${{class: "s2" + (s.theirs ? " theirs" : "") + (ticketSide.chosenKey() === s.key ? " chosen" : ""), "data-key": s.key}}><p>${asked(s) ? s.jira.text : sentence(s)}</p>${
      s.jira && s.jira.failed && html`<p>${s.jira.text}</p>`}${moves(s, busy, onMove)}${jumps(s)}<div class="subspoil"><${jiraComments.Spoiler} got=${got} k=${s.key} small/></div><//>`;
  };

  function Part({r, busy = false, onMove = () => {}, comments: got = null}) {
    const [, redraw] = useState(0);
    const toggle = key => () => { if (!expanded.has(key)) ticketSide.choose(key); expanded.has(key) ? expanded.delete(key) : expanded.add(key); redraw(n => n + 1); };
    const subs = r.subtasks, merged = (r.card || {}).merged || 0;
    subs.filter(asked).forEach(s => { const ask = s.key + ":" + s.jira.ask.point; if (!autoOpened.has(ask)) { autoOpened.add(ask); expanded.add(s.key); } });
    return html`<div class="tpart tksubs"><b>Subtasks · ${subs.length}</b>
      <div class="s2head">${counts(subs, merged)}</div>
      ${subs.map(s => line(s, expanded.has(s.key), toggle(s.key), busy, onMove, got))}
    </div>`;
  }

  const draw = (el, {r}) => render(html`<${Part} r=${r}/>`, el);

  // the samples, for the gallery: closed, not yours, building, asking you, with a PR
  const sub = (key, title, status, tone, more = {}) => Object.assign({key, title, url: "#", status, tone, now: null}, more);
  const story = more => Object.assign({key: "API-212", onPrs: "#my-prs/ticket/API-212", card: {merged: 2}, subtasks: [
    sub("API-213", "Refunds: Find the lost parcels", "Closed", "done", {now: {kind: "pr", label: "Nothing for you now:", text: "PR #107 is open, on My PRs.",
      href: "#my-prs/api/107"}}),
    sub("API-214", "Refunds: send the money back", "To Do", "todo", {theirs: true, now: {kind: "theirs", text: "Ana Lopes",
      title: "Not yours: PR Watch leaves it alone"}}),
    sub("API-215", "Refunds: tell the customer, in his language, with the amount and the reason", "In Progress", "prog",
      {now: {kind: "running", tone: "run", label: "Nothing for you now:", text: "it builds the change, 1 of 3 criteria.",
        title: "Building · the change, 1 of 3 criteria"}}),
    sub("API-216", "Refunds: answer the bank", "In Progress", "prog", {now: {kind: "asks", tone: "you", label: "You:",
      text: "answer its question before the build."}, card: {owner: "You:", say: "answer its question before the build."}}),
    sub("API-217", "Refunds: close the batch", "Closed", "done")]}, more);
  const expand = key => { expanded.add(key); };         // a link to a subtask's map opens its line first
  return Object.assign(part("ticketsubs", {draw, frame: "ticketsubs-frame", states: {
    "a story's subtasks": {r: story()},
    "no session of PR Watch's: no link": {r: story({onPrs: undefined, card: undefined})},
  }}), {Part, expand});
})();
