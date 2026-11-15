// ---------- jiracomment: one comment of a ticket's thread (ui/jiracomments/) ----------
// The author's first letter, the name, "3 h ago ↗" (a link to the comment in Jira, in a new tab; the day and time, and
// the edit's day, on hover) and the body drawn by ui/commentbody/. A body over 8 lines is cut with "Show all".
// c: {id, who, ago, full, body, url} (bin/tickets/jiracomments.py's row).
const jiraComment = (() => {
  const {html, render, useState, useEffect, useRef} = htmPreact;

  // Its body is cut at 8 lines (class fold, ui/fold/'s box, measured once it is on the page) until "Show all" is pressed.
  function Comment({c}) {
    const text = useRef(null);
    const [over, setOver] = useState(null), [all, setAll] = useState(false);
    useEffect(() => { const el = text.current; if (el) setOver(el.scrollHeight > el.clientHeight + 1); }, [c.id]);
    const cut = !all && over !== false;
    return html`<div class="cm"><span class="av" aria-hidden="true">${(c.who || "?").charAt(0).toUpperCase()}</span>
      <div class="cmb"><div class="cmh"><b>${c.who}</b><a class="cmt" href=${c.url} target="_blank" rel="noopener"
        title=${c.full}>${c.ago}<span class="tgo"> ↗</span></a></div>
        <div class=${"cmx" + (cut ? " fold" : "")} data-fold="" ref=${text}>${commentBody.of(c.body)}</div>
        ${cut && over && html`<button class="linkbtn cmall" onClick=${() => setAll(true)}>Show all</button>`}</div></div>`;
  }


  const draw = (el, {c}) => render(html`<${Comment} c=${c}/>`, el);

  // the samples, for the gallery: a list, a table, a code block, a link, a mention, a plain text, a long one
  const words = text => ({type: "text", text});
  const para = (...content) => ({type: "paragraph", content});
  const item = text => ({type: "listItem", content: [para(words(text))]});
  const cell = (type, text) => ({type, content: [para(words(text))]});
  const doc = (...content) => ({type: "doc", version: 1, content});
  const sample = (id, who, ago, body) => ({key: "ABC-8", id, who, ago, full: "Thu 16 Oct, 17:20", body,
    url: `https://acme.atlassian.net/browse/ABC-8?focusedCommentId=${id}`});
  const list = sample("1", "Ana Lopes", "2 d ago", doc(para({type: "mention", attrs: {text: "@Ben"}}, words(" the chart part is in. Plan:"),
    {type: "hardBreak"}, words("see "), {type: "text", text: "the PR", marks: [{type: "link", attrs: {href: "https://example.com/pull/7"}}]}),
    {type: "bulletList", content: [item("refund the price"), item("refund shows in the history")]}));
  const table = sample("2", "Ben Ruiz", "3 h ago", doc(para(words("Results of the run:")),
    {type: "table", content: [{type: "tableRow", content: [cell("tableHeader", "Order"), cell("tableHeader", "Gifts")]},
      {type: "tableRow", content: [cell("tableCell", "Voided"), cell("tableCell", "12")]}]},
    {type: "codeBlock", content: [words("settle(gift, price)")]}, para({type: "text", text: "done", marks: [{type: "strong"}]})));
  const plain = sample("3", "Me", "just now", "Thanks, merging.");
  const long = sample("4", "Ana Lopes", "1 w ago", doc(...Array.from({length: 12}, (_, n) => para(words(`Line ${n + 1} of a long comment that goes on.`)))));
  return Object.assign(part("jiracomment", {kind: "card", note: "One comment of a ticket.", draw, frame: "jiracomment-frame", states: {
    "a list, a link, a mention": {c: list}, "a table and a code block": {c: table}, "plain text": {c: plain}, "long (Show all)": {c: long},
  }}), {Comment, samples: [list, table, plain]});
})();
