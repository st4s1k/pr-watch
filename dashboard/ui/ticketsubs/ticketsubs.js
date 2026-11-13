// ---------- Subtasks · N: the part of a story's opened card on My tickets that lists its subtasks ----------
// The maintainer, 2026-10-22: "it's confusing that my tickets title opens a panel and list of subtasks"
// (specs/ticket-redesign.md): a story's row opens its one card, and its subtasks are this part of it, never rows under
// the story. A one-line head, "Subtasks · 7 · 6 closed, 1 not yours · 5 PRs merged", then a box per subtask, in two lines: key ↗ (the
// box's one link, to Jira), short title (the whole one on hover) and its status (a dot and the kind's colour); then where
// it is ("Nothing left" once it is closed, else its session's sentence, else its owner line's words; "· 2 comments" after).
// A subtask never opens (the maintainer, 2026-10-25: "do we need expandable subtasks? what could be their content?"): a
// click on its box but its key picks it for the side column (ui/ticketside/), where its comments, "My PRs" (ui/tabjump/)
// and "Stages" are; the picked box has a blue tint. A subtask with a Jira move asked of you has Move and Not now, and a
// subtask's own button (its "button": Resume, Build it) is there too (onSub(subtask)), in one column at the right of
// the first row, after the status, at the card's right edge, the same right edge on every line (the maintainer, 2026-11-06:
// "should be aligned right", then "all the way to the right, after the status"); the columns fit their content, so a line
// with no button gives its width to the title (2026-11-06 12:54), and the subtasks step in under the story's key. Move and
// Not now are in the second row, at the right edge (onMove(subtask, yes)). comments: the one read of the story's card (jiraComments.useComments).
// r: the story's row (bin/tickets/view.py's line: "subtasks", "onPrs", "card" with "merged"). A part of My tickets'
// plugin: ui/tickettab/ fetches it with ui/ticketcard/ (dashboard/pages.py's LATER).
const ticketSubs = (() => {
  const {html, render} = htmPreact;
  const closed = s => s.tone === "done";
  const prs = n => `${n} ${n === 1 ? "PR" : "PRs"} merged`;
  const owner = n => n.kind === "theirs" ? `${n.text}'s` : n.label ? `${n.label} ${n.text}` : n.text;

  // "6 closed, 1 not yours · 5 PRs merged"
  const counts = (subs, merged) => [`${subs.filter(closed).length} closed` + (subs.some(s => s.theirs)
    ? `, ${subs.filter(s => s.theirs).length} not yours` : ""), merged > 0 && prs(merged)].filter(Boolean).join(" · ");

  const asked = s => s.jira && s.jira.ask;              // a Jira move asked of you on this subtask
  const stuck = s => s.jira && s.jira.stuck;           // a Jira move with no path: its words are the line's owner, amber in the row
  // the subtask's own button (Resume, Build it: Rust runs one session per subtask, the maintainer, 2026-11-06; Start is the
  // story row's, 2026-11-10): the column at the far right, after the status, the same right edge on every line, no width on a line with none
  const own = (s, busy, onSub) => s.button && html`<span class="s2act"><button class=${"small" + (s.button.primary ? " primary" : "")}
    disabled=${busy} onClick=${() => onSub(s)}>${s.button.label}</button></span>`;
  // a Jira move's Move and Not now: in the words row, at the right edge, beside the question they answer, so they take no width
  // from the title in the first row (the maintainer, 2026-11-06 12:54: the columns fit their content)
  const move = (s, busy, onMove) => asked(s) && html`<span class="s2ask"><button class="small primary" disabled=${busy}
    onClick=${() => onMove(s, true)}>Move</button><button class="small" disabled=${busy} onClick=${() => onMove(s, false)}>Not now</button></span>`;
  // its place in the order of the story's subtasks ("1st", "2nd", "next"): before the words, on every open subtask (the story row's Start starts them)
  const place = s => s.turn && s.turn.place && html`<span class="s2pl">${s.turn.place}</span>`;
  const comments = (got, key) => { const n = jiraComments.count(got, key); return n > 0 && html`<span class="s2cm"> · ${n} ${n === 1 ? "comment" : "comments"}</span>`; };
  // where a subtask is: why its press was refused (for a minute, as on a story row), the move asked of you, a failed one, its place in the order, its session's owner line, else the words of its row
  // a closed one always says "Nothing left", whatever its card says; the dot of "· 2 comments" follows no full stop
  const words = (s, why) => why(s) || (asked(s) || stuck(s) ? `You: ${s.jira.text}` : s.jira && s.jira.failed ? s.jira.text
    : closed(s) ? "Nothing left" : s.turn && s.turn.text ? s.turn.text : s.card ? `${s.card.owner} ${s.card.say}` : s.now ? owner(s.now) : "No session on it");
  const line = (s, busy, onMove, onSub, got, why) => {
    const chosen = ticketSide.chosenKey() === s.key, pick = () => ticketSide.choose(s.key);
    const text = words(s, why), said = jiraComments.count(got, s.key) > 0 ? text.replace(/\.$/, "") : text;
    return html`<div key=${s.key} data-key=${s.key} role="button" tabIndex="0" aria-current=${chosen ? "true" : undefined}
      class=${"s2" + (s.theirs ? " theirs" : "") + (chosen ? " chosen" : "")}
      onClick=${event => { if (!foldPiece.inside(event)) pick(); }} onKeyDown=${foldPiece.keyed(pick)}>
      <a class="tkey" href=${s.url} target="_blank" rel="noopener">${s.key}<span class="tgo"> ↗</span></a>
      <span class="s2t" title=${s.title}>${s.title}</span>
      <span class=${"s2st" + (s.tone ? " " + s.tone : "")}>${s.status}</span>
      ${own(s, busy, onSub)}
      <span class=${"s2nx" + (asked(s) ? " asking" : "")}>${place(s)}<span class=${"says" + (asked(s) || stuck(s) ? " you" : "")} title=${said}>${said}${comments(got, s.key)}</span>${move(s, busy, onMove)}</span>
    </div>`;
  };

  function Part({r, busy = false, onMove = () => {}, onSub = () => {}, comments: got = null, why = () => ""}) {
    const subs = r.subtasks, merged = (r.card || {}).merged || 0;
    return html`<div class="tpart tksubs"><b>Subtasks · ${subs.length}<span class="s2cnt"> · ${counts(subs, merged)}</span></b>
      <div class="fpbody"><div class="fpin s2list">${subs.map(s => line(s, busy, onMove, onSub, got, why))}</div></div>
    </div>`;
  }

  const draw = (el, {r, comments, why}) => render(html`<${Part} r=${r} comments=${comments} why=${why}/>`, el);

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
    sub("API-218", "Refunds: answer the bank's second question", "In Progress", "prog", {card: {owner: "You:",
      say: "its session ended. Resume goes on from its plan."}, button: {act: "start", label: "Resume"}}),
    sub("API-217", "Refunds: close the batch", "Closed", "done")]}, more);
  return Object.assign(part("ticketsubs", {kind: "row", note: "A story's subtasks, a row each.",
    lacks: {hover: "None. Not checked.", disabled: "None. Not checked.", busy: "None. Not checked.", error: "None. Not checked."},
    draw, frame: "ticketsubs-frame", states: {
    normal: {r: story()},
    "no session of PR Watch's": {r: story({onPrs: undefined, card: undefined})},
    "closed ones, a comment and no session": {r: {key: "API-212", subtasks: [   // a closed one says "Nothing left", card or not
      sub("API-213", "Refunds: Find the lost parcels", "Closed", "done", {card: {owner: "Nothing for you now:", say: "the delivery is done."}}),
      sub("API-214", "Refunds: close the batch", "Closed", "done"),
      sub("API-215", "Refunds: tell the customer", "In Progress", "prog"),
      sub("API-216", "Refunds: answer the bank", "In Progress", "prog",
        {card: {owner: "You:", say: "its session ended. Resume goes on from its plan."}})]},
      comments: {ok: true, rows: [{key: "API-213"}, {key: "API-216"}, {key: "API-216"}]}},
    "the order before Start": {r: {key: "API-212", subtasks: [   // the story row's Start has not been pressed: each says its place
      sub("API-213", "Refunds: Find the lost parcels", "To Do", "todo", {turn: {place: "1st", text: "Starts first, with the story"}}),
      sub("API-214", "Refunds: send the money back", "To Do", "todo", {turn: {place: "2nd", text: "Waits for API-213"}})]}},
    "the order after Start": {r: {key: "API-212", subtasks: [   // the first runs (its session's words), the next starts when its PR opens
      sub("API-213", "Refunds: Find the lost parcels", "In Progress", "prog", {turn: {place: "1st", text: ""}, now: {kind: "running", tone: "run",
        label: "Nothing for you now:", text: "it reads the ticket."}}),
      sub("API-214", "Refunds: send the money back", "To Do", "todo", {turn: {place: "next", text: "Starts when API-213's PR opens"}})]}},
    "a refused press": {r: {key: "API-212", subtasks: [   // the server refused Resume on the first: its line says why, for a minute
      sub("API-213", "Refunds: Find the lost parcels", "In Progress", "prog", {card: {owner: "You:",
        say: "its session ended. Resume goes on from its plan."}, button: {act: "start", label: "Resume"}}),
      sub("API-214", "Refunds: send the money back", "To Do", "todo")]},
      why: s => s.key === "API-213" ? "This ticket changed: reload" : ""},
  }}), {Part});
})();
