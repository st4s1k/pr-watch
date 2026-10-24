// ---------- jiracomments: the Comments spoiler of a ticket's card, everyone's comments as a thread ----------
// "› Comments · 4", closed at first, in the ticket card (ui/ticketcard/) after Flow; each subtask's detail has its own
// (ui/ticketsubs/). Open, a thread: a row per comment, oldest first, newest last (scrolled to the end): the author's
// first letter, the name, "3 h ago ↗" (a link to the comment in Jira, in a new tab; the day and time, and the edit's
// day, on hover) and the body drawn from Jira's own format (adf() below: text, lists, tables, code, quotes, panels,
// links, mentions). A body over 8 lines is cut with "Show all". None: "No comments yet." (no spoiler); a failed read:
// "Can't read Jira comments: <why>". Read once for the story and its subtasks when the card opens and again when the
// tab's read changes (GET /api/tickets/comments, bin/tickets/jiracomments.py); a spoiler stays open while the page
// stays loaded. Look: specs/ticket-redesign-comments.png (mockups/ticket-redesign, A4 with A5's one surface).
const jiraComments = (() => {
  const {html, render, useState, useEffect, useRef} = htmPreact;
  const PATH = "/api/tickets/comments";
  const opened = new Set();                             // the keys whose thread shows: kept while the page stays loaded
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

  // got: the answer of useComments; k: the ticket whose comments these are; small: a subtask's
  function Spoiler({got, k, small = false}) {
    const [, redraw] = useState(0);
    const thread = useRef(null), open = opened.has(k), n = count(got, k);
    const fade = () => thread.current.classList.toggle("scrolled", thread.current.scrollTop > 0);   // the top fade only over what scrolled under it
    useEffect(() => { if (open && thread.current) { thread.current.scrollTop = thread.current.scrollHeight; fade(); } }, [open, n]);
    if (got && !got.ok) return html`<p class="jcfail">${got.message}</p>`;
    if (got && n === 0) return html`<p class="jcnone">No comments yet.</p>`;
    const toggle = () => { open ? opened.delete(k) : opened.add(k); redraw(x => x + 1); };
    return html`<div class=${"jcspoil" + (small ? " small" : "")}><button class="spoil" aria-expanded=${open ? "true" : "false"}
      onClick=${toggle}><span class=${caretUi.cls(open)} aria-hidden="true"></span>Comments${got && html`<span class="n">· ${n}</span>`}</button>
      ${open && (got ? html`<div class="fpbody"><div class="thread" ref=${thread} onScroll=${fade}>${got.rows.filter(c => c.key === k).map(c => html`<${jiraComment.Comment} key=${c.id} c=${c}/>`)}</div></div>`
        : html`<p class="jcwait">Reading Jira…</p>`)}</div>`;
  }

  const draw = (el, {k = "ABC-8", got, small = false}) => { opened.add(k); render(html`<${Spoiler} got=${got} k=${k} small=${small}/>`, el); };

  // the samples, for the gallery: comments, none, failed, on a phone
  const says = (...list) => ({ok: true, rows: list});
  return Object.assign(part("jiracomments", {draw, frame: "jiracomments-frame", states: {
    "comments": {got: says(...jiraComment.samples)},
    "none": {got: says()},
    "failed": {got: {ok: false, message: "Can't read Jira comments: HTTP 500"}},
    "on a phone": {got: says(...jiraComment.samples.slice(0, 2)), frame: "jiracomments-frame narrow"},
  }}), {useComments, Spoiler, count});
})();
