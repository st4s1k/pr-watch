// ---------- the dot before a repo's name on the Repos list: main's own CI (bin/mainci.py, the cards' mainCi) ----------
// The accepted look: specs/main-ci-dot-accepted.png (mockups/repos-cidot2). Dim green: main's checks passed; red with a
// halo: one failed; blue: they run; a grey ring: not read yet, or main has none. With a mouse, its hover or keyboard
// focus shows what the colour means under the row, and a click on a red dot opens the failing check's page. A phone has
// no hover: a tap shows the words, a second tap on a red dot opens its page, a tap elsewhere hides them. A read that
// failed keeps the last colour, and its words say when it was last read ("as of 14:30").
const ciDot = (() => {
  const {html, render, useState, useRef, useEffect} = htmPreact;
  const HOVER = matchMedia("(hover: hover)").matches;
  const HINT = HOVER ? "click the dot for its page" : "tap the dot again for its page";

  const failed = c => {                                // the first failing check, and the way to its page
    const first = (c.failing || [])[0] || {};
    return `${first.name || "a check"} failed${first.url ? " · " + HINT : ""}`;
  };
  const WORDS = {                                      // mainci's states: the dot's tone, its words' head and line
    green: () => ["green", "main green", "its checks passed"],
    red: (c, when) => ["red", "main red" + (c.redSince ? " since " + when(c.redSince) : ""), failed(c)],
    running: () => ["run", "main running", "its checks still run"],
    none: () => ["grey", "no checks on main", "its newest commit has none"],
    unknown: () => ["grey", "main not read yet", "the next check reads it"],
  };

  // a dot's words from a repo's mainCi (null: not read yet): {tone, head, line, url}; url only on red, the failing
  // check's page. when(iso) says a time as the page does
  function of(ci, when) {
    const c = ci || {}, state = WORDS[c.state] ? c.state : "unknown";
    const [tone, head, line] = WORDS[state](c, when);
    const stale = !c.error ? "" : c.readAt ? " · as of " + when(c.readAt) : " · its read failed";
    return {tone, head, line: line + stale, url: (state === "red" && ((c.failing || [])[0] || {}).url) || ""};
  }

  function Dot({said, open = false}) {                 // said: of()'s words; open: its words shown (the gallery)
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

  // the gallery: one row per dot, its words beside it, or open under it
  const draw = (el, {rows}) => render(rows.map(row => html`<div class="repo-line" key=${row.name}><${Dot} said=${row.said}
    open=${row.open}/><span class="count">${row.name}</span></div>`), el);
  const at = iso => iso.slice(11, 16);                 // the gallery's clock: the stamp's own time
  const sampleOf = (state, more) => of(Object.assign({state}, more), at);
  // the gallery's dots, the Repos list's gallery rows too
  const sample = {green: sampleOf("green"), running: sampleOf("running"), none: sampleOf("none"), unknown: sampleOf(null),
    red: sampleOf("red", {redSince: "2026-10-12T14:02:00Z",
      failing: [{name: "build (ubuntu-latest)", url: "https://github.com/acme/api/actions/runs/1"}]})};
  return Object.assign(part("cidot", {draw, frame: "panel repos", states: {
    "each colour": {rows: [{name: "passed", said: sample.green}, {name: "failed", said: sample.red},
      {name: "running", said: sample.running}, {name: "no checks", said: sample.none}, {name: "not read yet", said: sample.unknown}]},
    "red, its words": {rows: [{name: "failed", said: sample.red, open: true}, {name: "running", said: sample.running},
      {name: "no checks", said: sample.none}]},
    "its read failed": {rows: [{name: "failed", open: true, said: sampleOf("red", {error: "HTTP 502", readAt: "2026-10-12T14:30:00Z",
      failing: [{name: "build"}]})}, {name: "passed", said: sample.green}, {name: "running", said: sample.running}]},
  }}), {of, Dot, sample});
})();
