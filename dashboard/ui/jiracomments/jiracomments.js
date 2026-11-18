// ---------- jiracomments: "Comments · N", the end of My tickets' side column, everyone's comments as a thread ----------
// The part of the side column (ui/ticketside/), open, no spoiler: the chosen ticket's own comments, a row per comment,
// oldest first, newest last (a reply sits indented under its thread's first comment, oldest reply first, a thin line at the left), scrolling with the column: the author's first letter, the name, "3 h ago ↗" (a link to the
// comment in Jira, in a new tab; the day and time, and the edit's day, on hover) and the body drawn from Jira's own
// format (adf() below: text, lists, tables, code, quotes, panels, links, mentions), whole, never cut. Reading: "Reading Jira…"; none: "No comments yet."; a failed read: "Can't read Jira comments: <why>".
// A story's card reads once for the story and its subtasks (ui/ticketcard/) for the counts on the subtask lines
// ("· 2 comments"); the column reads for its ticket and again when the tab's read changes (GET /api/tickets/comments,
// bin/tickets/jiracomments.py). Look: ~/.pr-watch-dev/mockups/specs/ticket-redesign-comments.png (mockups/ticket-redesign, A4 with A5's one surface).
const jiraComments = (() => {
  const {html, render, useState, useEffect} = htmPreact;
  const PATH = "/api/tickets/comments";
  const fetched = ({key}) => api.get(PATH, {key})
    .catch(failure => ({ok: false, message: `Can't read Jira comments: ${failure.message || "no answer"}`}));

  // k: the story's key; stamp: changes when the tab's read does (it reads again); read({key}): its {ok, rows, message}
  // (the server's, by default). Returns the answer, null until it is in.
  function useComments(k, stamp, read = fetched) {
    const [got, setGot] = useState(null);
    useEffect(() => { let on = true; read({key: k}).then(answer => on && setGot(answer)).catch(() => {}); return () => { on = false; }; },
      [k, stamp]);
    return got;
  }
  const count = (got, key) => got && got.ok ? got.rows.filter(c => c.key === key).length : 0;

  // One ticket's rows as threads, [{c, replies}], oldest first. Jira's threads are one level deep: a row is a reply only when its
  // `parent` is the id of a row with no parent of its own; every other row (an orphan too) is a first comment, none is lost.
  function threads(list) {
    const firsts = list.filter(c => !c.parent || !list.some(p => p.id === c.parent && !p.parent));
    return firsts.map(c => ({c, replies: c.parent ? [] : list.filter(r => r.parent === c.id)}));
  }

  // got: the answer of useComments; k: the ticket whose comments these are
  function Thread({got, k}) {
    const n = count(got, k);
    return html`<div class="jcthread"><b>Comments${got && got.ok && ` \u00b7 ${n}`}</b>${
      !got ? html`<p class="jcwait">Reading Jira…</p>`
      : !got.ok ? html`<p class="jcfail">${got.message}</p>`
      : n === 0 ? html`<p class="jcnone">No comments yet.</p>`
      : threads(got.rows.filter(c => c.key === k)).map(({c, replies}) => html`<${jiraComment.Comment} key=${c.id} c=${c}/>${
        replies.length > 0 && html`<div class="jcreplies">${replies.map(r => html`<${jiraComment.Comment} key=${r.id} c=${r}/>`)}</div>`}`)}</div>`;
  }

  const draw = (el, {k = "ABC-8", got}) => render(html`<${Thread} got=${got} k=${k}/>`, el);

  // the samples, for the UI kit: comments, none, failed, on a phone
  const says = (...list) => ({ok: true, rows: list});
  return Object.assign(part("jiracomments", {kind: "card", note: "A ticket's comments.", draw, frame: "jiracomments-frame", states: {
    "comments": {got: says(...jiraComment.samples)},
    "a thread": {got: says(...jiraComment.samples.slice(0, 3).map((c, i) => i === 1 ? {...c, parent: jiraComment.samples[0].id} : c))},
    "none": {got: says()},
    "failed": {got: {ok: false, message: "Can't read Jira comments: HTTP 500"}},
    "on a phone": {got: says(...jiraComment.samples.slice(0, 2)), frame: "jiracomments-frame narrow"},
  }}), {useComments, Thread, count});
})();
