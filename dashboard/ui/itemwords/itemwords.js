// ---------- Item words: what a session was told, or what a push fixed, in words, never an id alone ----------
// The maintainer, 2026-10-22, on a card that read "is fixing c15190, c15191, …": "those hashes don't tell me
// anything". say(pr, ids, others) gives {line, rows}. The line counts each kind in the card's order, joined with "and": "2
// findings and 6 comments from Lena"; the first kind with one item says its first words instead, “Rename the amount
// field…”. Comments say who: the first word of the GitHub name, else the login before "-"; three or more, "from 3
// teammates". rows: one per item, {id, prefix (its first words, muted), fix (the session's own answer for it, one
// line), comment (the teammate's whole text), answer (the fix's whole text), suffix (muted: the id of one the card
// no longer has, or the other PR a comment came from), unknown}. others: the comments of other PRs a push carried
// (bin/fixpush/others.py), rows too. The maintainer, 2026-10-27, on a hover box of a comment over the cards: "wtf is
// this format": a row has no hover box; a click opens its own fold, the comment then the fix, code as the chat shows
// it (ui/chat/chattext.js). The words are the card's items (ui/mineitems/ named()). Line(): the line, a blue fold,
// phrasing only (it sits in a sentence's <p>); Rows(): under it; one useFold() of the component drawing both redraws
// them. The session line (ui/minemove/) puts the rows under its sentence. Push() and Panel(): the Push
// step's "fixed 3 ⌄" and the small panel hanging from it, with the rows (ui/minestrip/, ui/autofix/).
const itemWords = (() => {
  const {html, render, useState} = htmPreact;
  const count = mineSay.count;
  const NOUNS = {finding: "finding", comment: "comment", change: "handed change", check: "failing check"};   // the line's order
  const ITEM = "item";                                  // an id not found, or a kind the line does not name
  const GONE = "Not on the card any more", WORDLESS = "No words on the card";
  const WORDS = 40;                                     // characters of one item's first words in the line, at most

  const few = text => {                                 // cut at a word, "…" after it
    if (text.length <= WORDS) return text;
    const cut = text.slice(0, WORDS + 1), space = Math.max(cut.lastIndexOf(" "), cut.lastIndexOf("\n"));
    return ((space < 0 ? cut : cut.slice(0, space).trimEnd()) || text.slice(0, WORDS)) + "…";
  };
  const firstOf = i => (i.kind === "comment" ? i.words : i.title) || "";
  const firstLine = text => String(text || "").trim().split("\n")[0].trim();
  const FULL = {                                        // an item's whole text, by kind; else its title
    comment: i => ((i.item.comments || [])[0] || {}).text || i.words,
    finding: i => i.item.title && i.item.problem ? `${i.title}. ${i.item.problem}` : i.item.problem || i.title,
    change: i => i.item.what || i.title,
  };
  const textOf = parts => (parts || []).map(p => p.kind === "code" ? "```\n" + p.text + "\n```" : p.kind === "text" ? p.text : "")
    .filter(Boolean).join("\n\n");                    // a reply's text and code, as markdown for the chat's renderer
  const FIXES = {                                       // [the fix in one line, the fix whole] by kind: the session's own answer for the item
    comment: (pr, i) => ((said => [said.why || firstLine(said.reply), said.reply || said.why])(i.item.said || {})),
    finding: (pr, i) => {                               // the newest reply of the fix session (not the review's)
      const mine = (((pr.thread || {}).threads || {})[i.id] || []).filter(m => m.who !== "review"), parts = (mine.pop() || {}).parts || [];
      return [firstLine(textOf(parts.filter(p => p.kind === "text"))), textOf(parts)];
    },
    change: (pr, i) => [firstLine((i.item.done || {}).did), (i.item.done || {}).did],
  };
  const row = (pr, i, done) => (first => first      // done: a push's list, where an item with no answer says "fixed"
    ? (([fix, answer]) => ({id: i.id, prefix: few(first), fix: fix || (done ? "fixed" : ""), answer: answer || "",
      comment: (FULL[i.kind] || (one => one.title))(i) || first, suffix: ""}))((FIXES[i.kind] || (() => []))(pr, i))
    : {id: i.id, prefix: "", fix: WORDLESS, comment: "", answer: "", suffix: i.id})(firstOf(i));   // no words: the id shows, muted
  const gone = id => ({id, prefix: "", fix: GONE, comment: "", answer: "", suffix: id});

  const shortName = i => String(i.name || "").trim().split(/\s+/)[0] || String(i.who || "").split("-")[0];
  function from(items) {                                // " from Lena", " from Lena and ana", " from 3 teammates"
    const names = [...new Map(items.map(i => [i.who, shortName(i)])).values()];
    return ` from ${names.length > 2 ? `${names.length} teammates` : names.join(" and ")}`;
  }
  const listed = parts => parts.length < 3 ? parts.join(" and ") : `${parts.slice(0, -1).join(", ")} and ${parts[parts.length - 1]}`;

  const asItem = o => ({kind: "comment", who: o.by, name: o.name, words: o.words});   // a comment of another PR, as the line counts it
  const other = o => ({id: o.id, prefix: shortName(asItem(o)) || o.id, fix: o.fix || "fixed", comment: o.text || o.words,
    answer: o.fix || "", suffix: o.pr ? `(#${o.pr})` : ""});

  function say(pr, given, others = [], done = false) {  // {line, rows}; done: rows of a push, an item with no answer "fixed"
    const ids = [...new Set(given)], known = new Map(mineItems.named(pr).map(i => [i.id, i]));
    const kindOf = id => known.has(id) && NOUNS[known.get(id).kind] ? known.get(id).kind : ITEM;
    const groups = [...Object.keys(NOUNS), ITEM].map(kind => [kind, ids.filter(id => kindOf(id) === kind), kind === "comment" ? others : []])
      .filter(([, of, more]) => of.length + more.length);
    let quoted = false;                                 // the first kind of one item says its words
    const parts = groups.map(([kind, of, more]) => {
      const items = [...of.map(id => known.get(id)), ...more.map(asItem)], words = kind !== ITEM && items.length === 1 && firstOf(items[0]);
      const head = !quoted && words ? (quoted = true, `“${few(words)}”`) : count(items.length, NOUNS[kind] || ITEM);
      return head + (kind === "comment" ? from(items) : "");
    });
    const rows = groups.flatMap(([, of, more]) => [...of.map(id => known.has(id) ? row(pr, known.get(id), done) : gone(id)), ...more.map(other)]);
    return {line: listed(parts), rows};
  }

  const opened = new Set();                             // the folds you opened, by k and k + " " + id: a redraw keeps them
  const toggle = key => { opened.has(key) ? opened.delete(key) : opened.add(key); };
  function useFold() {                                  // flip(key): opens or closes a fold, and redraws the component using it
    const [, redraw] = useState(0);
    return key => { toggle(key); redraw(n => n + 1); };
  }
  const Line = ({pr, ids, k, flip}) => html`<button type="button" class="linkbtn iwopen" aria-expanded=${opened.has(k)}
    onClick=${() => flip(k)}>${say(pr, ids).line}<span class=${caretUi.cls(opened.has(k))} aria-hidden="true"></span></button>`;
  const opening = r => chatText.html(r.comment) + (r.answer ? `<p class="iwlab">Fix</p>${chatText.html(r.answer)}` : "");   // the comment, then the fix
  const words = r => html`${r.fix && r.prefix && html`<span class="iwpre">${r.prefix}:</span>`}<span>${r.fix || r.prefix}</span>${
    r.suffix && html`<span class="iwid">${r.suffix}</span>`}`;   // muted first words and the fix; with no fix, the first words alone
  const Row = ({r, k, flip}) => (key => html`<div role="listitem" class="iwrow">${r.comment
    ? html`<button type="button" class="iwfirst" aria-expanded=${opened.has(key)} onClick=${() => flip(key)}><span class=${
      caretUi.cls(opened.has(key))} aria-hidden="true"></span>${words(r)}</button>${
      opened.has(key) && html`<div class="iwfull cht-text" dangerouslySetInnerHTML=${{__html: opening(r)}}></div>`}`   // nothing to open: a plain row
    : html`<div class="iwfirst">${words(r)}</div>`}</div>`)(`${k} ${r.id}`);
  const List = ({pr, ids, others, k, flip, done}) => html`<div class="iwrows" role="list">${
    say(pr, ids, others, done).rows.map(r => html`<${Row} r=${r} k=${k} flip=${flip}/>`)}</div>`;
  const Rows = props => opened.has(props.k) && html`<${List} ...${props}/>`;
  // The Push step's fix list (the maintainer, 2026-10-27, look B of mockups/pushed-in-push-step/): "fixed 3 ⌄" in the
  // step (on a phone the step's word itself: "pushed ⌄"), a small panel hanging from the step with the rows. line: the
  // card's push line, {sha, ids, others}.
  const total = (pr, line) => say(pr, line.ids || [], line.others).rows.length;
  const Push = ({pr, line, k, flip, word}) => html`<button type="button" class="linkbtn iwopen" aria-expanded=${opened.has(k)}
    onClick=${() => flip(k)}>${word || `fixed ${total(pr, line)}`}<span class=${caretUi.cls(opened.has(k))} aria-hidden="true"></span></button>`;
  const Panel = ({pr, line, k, flip}) => opened.has(k) && html`<div class="ppanel"><i class="notch"></i><div class="pphead"><b>Last push ${
    String(line.sha).slice(0, 7)}</b> · fixed ${total(pr, line)}</div><${List} pr=${pr} ids=${line.ids} others=${line.others} k=${k} flip=${flip} done=${true}/></div>`;
  function Together(props) {                            // the gallery's: the line and its rows, or a push's button and panel
    const flip = useFold();
    return props.line ? html`<${Push} ...${props} flip=${flip}/><${Panel} ...${props} flip=${flip}/>`
      : html`<${Line} ...${props} flip=${flip}/><${Rows} ...${props} flip=${flip}/>`;
  }

  const draw = (el, props) => render(html`<${Together} ...${props}/>`, el);
  const pr = {repo: "api", number: 195, review: {findings: [
      {id: "f1", severity: "major", title: "AC 9 line lost when the month then fails", problem: "The line goes when the next month fails."}]},
    fromReviewers: {threads: ["Rename the amount field to total", "Why a new clock here?"].map((text, n) => ({id: `T${n}`,
      label: `c70${n}`, by: "lena-park", name: "Lena Park", comments: [{id: 700 + n, by: "lena-park", text}]}))},
    handed: [{id: "h1", what: "Use the shared clock", done: {did: "the clock is the shared one now"}}],
    thread: {threads: {f1: [{who: "API-12", at: "2026-10-06T20:27:00Z", parts: [{kind: "text", text: "Bounded the loop with MAX_TRIES."},
      {kind: "code", text: "for _ in range(MAX_TRIES): retry()"}]}]}}};
  const push = {sha: "468f9df0c1", ids: ["f1", "h1", "c700"], others: [{id: "c15502", pr: 200, by: "roman-k", name: "Roman Kay",
    words: "Keep the scale at 2 decimals", text: "Keep the scale at 2 decimals.\nUse `quantize`.", fix: "scale kept with quantize"}]};
  return Object.assign(part("itemwords", {kind: "other", note: "What a session was told, in words.", draw, frame: "panel", states: {
    "two comments by one teammate": {pr, ids: ["c700", "c701"], k: "gallery comments"},
    "a finding and a handed change": {pr, ids: ["f1", "h1"], k: "gallery two"},
    "an id not found": {pr, ids: ["f1", "c9"], k: "gallery gone"},
    "a push's fix list": {pr, line: push, k: "gallery push"},
  }}), {say, useFold, toggle, Line, Rows, Push, Panel, draw});
})();
