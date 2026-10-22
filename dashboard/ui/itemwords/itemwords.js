// ---------- Item words: what a session was told, or what a push fixed, in words, never an id alone ----------
// The maintainer, 2026-10-22, on a card that read "is fixing c15190, c15191, …": "those hashes don't tell me
// anything". say(pr, ids) gives {line, rows}. The line counts each kind in the card's order, joined with "and": "2
// findings and 6 comments from Lena"; the first kind with one item says its first words instead, “Rename the amount
// field…”. Comments say who: the first word of the GitHub name, else the login before "-"; three or more, "from 3
// teammates". rows: one per item, {id, first (its first line), full (the whole text), unknown}. An id the card no
// longer has, or an item with no words, says so in its row, the id a muted suffix. The words are the card's items
// (ui/mineitems/ named()). Line(): the line, a blue fold, phrasing only (it sits in a sentence's <p>); Rows(): under
// it, each cut at its width, the whole on hover and in the row's own fold; one useFold() of the component drawing
// both redraws them. Items(): both, for the push line (ui/autofix/); the session line (ui/minemove/) puts the rows
// under its sentence.
const itemWords = (() => {
  const {html, render, useState} = htmPreact;
  const count = mineSay.count;
  const NOUNS = {finding: "finding", comment: "comment", change: "handed change", check: "failing check"};   // the line's order
  const ITEM = "item";                                  // an id not found, or a kind the line does not name
  const GONE = "Not on the card any more", WORDLESS = "No words on the card";
  const WORDS = 40;                                     // characters of one item's first words in the line, at most

  const few = text => {                                 // cut at a word, "…" after it
    if (text.length <= WORDS) return text;
    return (text.slice(0, WORDS + 1).replace(/\s+\S*$/, "") || text.slice(0, WORDS)) + "…";
  };
  const firstOf = i => (i.kind === "comment" ? i.words : i.title) || "";
  const FULL = {                                        // an item's whole text, by kind; else its title
    comment: i => ((i.item.comments || [])[0] || {}).text || i.words,
    finding: i => i.item.title && i.item.problem ? `${i.title}. ${i.item.problem}` : i.item.problem || i.title,
    change: i => i.item.what || i.title,
  };
  const row = i => (first => first ? {id: i.id, first, full: (FULL[i.kind] || (one => one.title))(i) || first, unknown: false}
    : {id: i.id, first: WORDLESS, full: WORDLESS, unknown: true})(firstOf(i));   // unknown: the id shows, muted
  const gone = id => ({id, first: GONE, full: GONE, unknown: true});

  const shortName = i => String(i.name || "").trim().split(/\s+/)[0] || String(i.who || "").split("-")[0];
  function from(items) {                                // " from Lena", " from Lena and ana", " from 3 teammates"
    const names = [...new Map(items.map(i => [i.who, shortName(i)])).values()];
    return ` from ${names.length > 2 ? `${names.length} teammates` : names.join(" and ")}`;
  }
  const listed = parts => parts.length < 3 ? parts.join(" and ") : `${parts.slice(0, -1).join(", ")} and ${parts[parts.length - 1]}`;

  function say(pr, given) {                             // {line, rows}
    const ids = [...new Set(given)], known = new Map(mineItems.named(pr).map(i => [i.id, i]));
    const kindOf = id => known.has(id) && NOUNS[known.get(id).kind] ? known.get(id).kind : ITEM;
    const groups = [...Object.keys(NOUNS), ITEM].map(kind => [kind, ids.filter(id => kindOf(id) === kind)]).filter(([, of]) => of.length);
    let quoted = false;                                 // the first kind of one item says its words
    const parts = groups.map(([kind, of]) => {
      const items = of.map(id => known.get(id)), words = kind !== ITEM && of.length === 1 && firstOf(items[0]);
      const head = !quoted && words ? (quoted = true, `“${few(words)}”`) : count(of.length, NOUNS[kind] || ITEM);
      return head + (kind === "comment" ? from(items) : "");
    });
    const rows = groups.flatMap(([, of]) => of.map(id => known.has(id) ? row(known.get(id)) : gone(id)));
    return {line: listed(parts), rows};
  }

  const opened = new Set();                             // the folds you opened, by k and k + " " + id: a redraw keeps them
  function useFold() {                                  // flip(key): opens or closes a fold, and redraws the component using it
    const [, redraw] = useState(0);
    return key => { opened.has(key) ? opened.delete(key) : opened.add(key); redraw(n => n + 1); };
  }
  const Line = ({pr, ids, k, flip}) => html`<button type="button" class="linkbtn iwopen" aria-expanded=${opened.has(k)}
    onClick=${() => flip(k)}>${say(pr, ids).line}<span class=${caretUi.cls(opened.has(k))} aria-hidden="true"></span></button>`;
  const Row = ({r, k, flip}) => (key => html`<div role="listitem" class="iwrow"><button type="button" class="iwfirst" title=${r.full}
    aria-expanded=${opened.has(key)} onClick=${() => flip(key)}>${r.first}${r.unknown && html` <span class="iwid">${r.id}</span>`}</button>${
    opened.has(key) && html`<div class="iwfull">${r.full}</div>`}</div>`)(`${k} ${r.id}`);
  const Rows = ({pr, ids, k, flip}) => opened.has(k) && html`<div class="iwrows" role="list">${
    say(pr, ids).rows.map(r => html`<${Row} r=${r} k=${k} flip=${flip}/>`)}</div>`;
  function Items(props) {                               // the line and its rows together
    const flip = useFold();
    return html`<${Line} ...${props} flip=${flip}/><${Rows} ...${props} flip=${flip}/>`;
  }

  const draw = (el, props) => render(html`<${Items} ...${props}/>`, el);
  const pr = {repo: "api", number: 195, review: {findings: [
      {id: "f1", severity: "major", title: "AC 9 line lost when the month then fails", problem: "The line goes when the next month fails."}]},
    fromReviewers: {threads: ["Rename the amount field to total", "Why a new clock here?"].map((text, n) => ({id: `T${n}`,
      label: `c70${n}`, by: "lena-park", name: "Lena Park", comments: [{id: 700 + n, by: "lena-park", text}]}))},
    handed: [{id: "h1", what: "Use the shared clock"}]};
  return Object.assign(part("itemwords", {draw, frame: "panel", states: {
    "two comments by one teammate": {pr, ids: ["c700", "c701"], k: "gallery comments"},
    "a finding and a handed change": {pr, ids: ["f1", "h1"], k: "gallery two"},
    "an id not found": {pr, ids: ["f1", "c9"], k: "gallery gone"},
  }}), {say, useFold, Line, Rows, Items, draw});
})();
