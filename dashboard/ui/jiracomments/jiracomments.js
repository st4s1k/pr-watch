// ---------- jiracomments: the Jira comments of a story's opened card, what your account posted for it ----------
// "Jira comments · N", closed at first, in the ticket card's named parts after Acceptance (ui/ticketcard/). Open, a
// row per comment you posted on the story or one of its subtasks, newest first: its time, the ticket's key ("· edited
// 17:31" when it was changed), its first line (the whole text on hover) and ↗ to the comment in Jira, in a new tab.
// None: "No comments posted yet."; a failed read: "Can't read Jira comments: <why>". Read when the card opens and
// again when the tab's read changes (GET /api/tickets/comments, bin/tickets/jiracomments.py); every row shows, the
// part scrolls past 12. The maintainer said yes (2026-10-16): the part, a row's time, key, first line and ↗, "edited"
// with the edit's time.
const jiraComments = (() => {
  const {html, render, useState, useEffect} = htmPreact;
  const PATH = "/api/tickets/comments";
  const fetched = ({key}) => api.get(PATH, {key})
    .catch(failure => ({ok: false, message: `Can't read Jira comments: ${failure.message || "no answer"}`}));

  const row = c => html`<div class="jcrow" key=${c.id}>
    <span class="jcmeta">${c.at} · ${c.key}${c.edited && ` · ${c.edited}`}</span>
    <span class="jcline" title=${c.text}>${c.line}</span>
    <a class="jcgo" href=${c.url} target="_blank" rel="noopener" aria-label=${`Open the comment on ${c.key} in Jira`}>↗</a>
  </div>`;

  // k: the story's key; stamp: changes when the tab's read does (it reads again); read({key}): its {ok, rows, message}
  // (the server's, by default)
  function JiraComments({k, stamp, read = fetched}) {
    const [got, setGot] = useState(null);
    useEffect(() => { let on = true; read({key: k}).then(answer => on && setGot(answer)).catch(() => {}); return () => { on = false; }; },
      [k, stamp]);
    const rows = got && got.ok ? got.rows : null;
    const body = !got ? html`<p class="jcwait">Reading Jira…</p>`
      : !got.ok ? html`<p class="jcfail">${got.message}</p>`
      : rows.length === 0 ? html`<p class="jcnone">No comments posted yet.</p>` : html`<div class="jcrows">${rows.map(row)}</div>`;
    return html`<details class="tpart jcpart"><summary><b>Jira comments${rows ? ` · ${rows.length}` : ""}</b></summary>
      <div class="jcbody">${body}</div></details>`;
  }

  const draw = (el, {k = "ABC-8", read}) => render(html`<${JiraComments} k=${k} stamp="" read=${read}/>`, el);

  const one = (key, id, at, line, edited = "") => ({key, id, at, edited, line, text: line + "\nThe rest of the comment.",
    url: `https://acme.atlassian.net/browse/${key}?focusedCommentId=${id}`});
  const says = answer => () => Promise.resolve(answer);
  const many = Array.from({length: 15}, (_, n) => one(n % 2 ? "ABC-9" : "ABC-8", String(100 + n), `16 Oct ${String(18 - n).padStart(2, "0")}:05`,
    `Comment number ${15 - n} on the story`));
  return Object.assign(part("jiracomments", {draw, frame: "jiracomments-frame", states: {
    "comments": {read: says({ok: true, rows: [one("ABC-9", "3", "16 Oct 17:20", "@ana the chart part is in", "edited 17:31"),
      one("ABC-8", "2", "16 Oct 12:02", "Plan posted: four criteria, the first is built"),
      one("ABC-8", "1", "15 Oct 09:40", "Started on it")]})},
    "none": {read: says({ok: true, rows: []})},
    "failed": {read: says({ok: false, message: "Can't read Jira comments: HTTP 500"})},
    "many": {read: says({ok: true, rows: many})},
    "on a phone": {read: says({ok: true, rows: many.slice(0, 3)}), frame: "jiracomments-frame narrow"},
  }}), {JiraComments});
})();
