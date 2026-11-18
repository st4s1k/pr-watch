// ---------- the dot before a repo's name on the Repos list: main's own CI (bin/mainred/mainci.py, the cards' mainCi) --
// The accepted look: ~/.pr-watch-dev/mockups/specs/main-ci-dot-accepted.png (mockups/repos-cidot2). Dim green: main's checks passed; red with a
// halo: one failed; blue: they run; a grey ring: not read yet, or main has none. With a mouse, its hover or keyboard
// focus shows what the colour means under the row. A click on a red dot opens the failing check's page; on a green or
// blue one, the checks page of the commit main was read on. A phone has no hover: a tap shows the words, a second tap
// on a red, green or blue dot opens its page, a tap elsewhere hides them. A read that failed keeps the last colour,
// and its words say when it was last read ("as of 14:30").
const ciDot = (() => {
  const {html, render, useState, useRef, useEffect} = htmPreact;
  const HOVER = matchMedia("(hover: hover)").matches;
  const hint = what => (HOVER ? "click the dot" : "tap the dot again") + " for its " + what;

  const first = c => (c.failing || [])[0] || {};       // the first failing check: {name, url (its page)}
  // mainci's states: the dot's tone, its words' head and line, and what a click opens (url, "" for nothing; what: its
  // hint's word). checks: the checks page of main's commit (checksOf())
  const WORDS = {
    green: (c, when, checks) => ["green", "main green", "its checks passed", checks, "checks"],
    red: (c, when) => ["red", "main red" + (c.redSince ? " since " + when(c.redSince) : ""),
      (first(c).name || "a check") + " failed", first(c).url || "", "page"],
    running: (c, when, checks) => ["run", "main running", "its checks still run", checks, "checks"],
    none: () => ["grey", "no checks on main", "its newest commit has none", ""],
    unknown: () => ["grey", "main not read yet", "the next check reads it", ""],
  };

  // the checks page on GitHub of the commit main's CI was read on (mainci's commit: its full sha), on the repo's host
  const checksOf = (c, {host, repo}) => (c.commit && host && repo
    ? `https://${host}/${repo}/commit/${c.commit}/checks` : "");

  // a dot's words from a repo's mainCi (null: not read yet): {tone, head, line, url}; url: what a click opens, the
  // failing check's page on red, main's commit's checks on green and blue, none on grey. when(iso) says a time as the
  // page does; cards: the repo's cards, {host, repo (owner/name)}
  function of(ci, when, cards) {
    const c = ci || {}, state = WORDS[c.state] ? c.state : "unknown";
    const [tone, head, words, url, what] = WORDS[state](c, when, checksOf(c, cards));
    const stale = !c.error ? "" : c.readAt ? " · as of " + when(c.readAt) : " · its read failed";
    return {tone, head, line: words + (url ? " · " + hint(what) : "") + stale, url};
  }

  function Dot({said, open = false}) {                 // said: of()'s words; open: its words shown (the UI kit)
    const [shown, show] = useState(false);
    const dot = useRef(null);
    useEffect(() => {                                  // a phone's words: a tap elsewhere hides them
      if (HOVER || !shown) return undefined;
      const away = e => { if (dot.current && !dot.current.contains(e.target)) show(false); };
      document.addEventListener("pointerdown", away);
      return () => document.removeEventListener("pointerdown", away);
    }, [shown]);
    const press = () => {
      if (said.url && (HOVER || shown)) window.open(said.url, "_blank", "noopener");
      else if (!HOVER) show(!shown);
    };
    const mouse = HOVER ? {onMouseEnter: () => show(true), onMouseLeave: () => show(false), onFocus: () => show(true),
      onBlur: () => show(false)} : {};                  // a phone's taps send these too: only the click counts there
    return html`<span ref=${dot} class=${"cidot " + said.tone} role="button" tabindex="0" aria-label=${said.head + ": " + said.line}
      ...${mouse} onClick=${press} onKeyDown=${e => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); press(); } }}></span>${(open || shown)
      && html`<div class=${"citip " + said.tone} aria-hidden="true"><b>${said.head}</b><span>${said.line}</span></div>`}`;
  }

  // the UI kit: one row per dot, its words beside it, or open under it
  const draw = (el, {rows}) => render(rows.map(row => html`<div class="repo-line" key=${row.name}><${Dot} said=${row.said}
    open=${row.open}/><span class="count">${row.name}</span></div>`), el);
  const at = iso => iso.slice(11, 16);                 // the UI kit's clock: the stamp's own time
  const sampleOf = (state, more) => of(Object.assign({state, commit: "c".repeat(40)}, more), at,
    {host: "github.com", repo: "acme/api"});
  // the UI kit's dots, the Repos list's UI kit rows too
  const sample = {green: sampleOf("green"), running: sampleOf("running"), none: sampleOf("none"), unknown: sampleOf(null),
    red: sampleOf("red", {redSince: "2026-10-12T14:02:00Z",
      failing: [{name: "build (ubuntu-latest)", url: "https://github.com/acme/api/actions/runs/1"}]})};
  return Object.assign(part("cidot", {kind: "other", note: "The dot before a repo's name: main's CI.", draw, frame: "panel repos", states: {
    "each colour": {rows: [{name: "passed", said: sample.green}, {name: "failed", said: sample.red},
      {name: "running", said: sample.running}, {name: "no checks", said: sample.none}, {name: "not read yet", said: sample.unknown}]},
    "red, its words": {rows: [{name: "failed", said: sample.red, open: true}, {name: "running", said: sample.running},
      {name: "no checks", said: sample.none}]},
    "green, its words": {rows: [{name: "passed", said: sample.green, open: true}, {name: "failed", said: sample.red},
      {name: "no checks", said: sample.none}]},
    "running, its words": {rows: [{name: "running", said: sample.running, open: true}, {name: "passed", said: sample.green},
      {name: "no checks", said: sample.none}]},
    "its read failed": {rows: [{name: "failed", open: true, said: sampleOf("red", {error: "HTTP 502", readAt: "2026-10-12T14:30:00Z",
      failing: [{name: "build"}]})}, {name: "passed", said: sample.green}, {name: "running", said: sample.running}]},
  }}), {of, Dot, sample});
})();
