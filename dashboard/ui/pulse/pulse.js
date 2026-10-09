// ---------- The pulse page: the dashboard at #pulse, a view-only page for a second screen, live ----------
// Panel B of mockups/pulse (the maintainer, 2026-10-08: "B, I want main's CI"). No buttons. On top, what moved since
// your last visit to the dashboard on this Mac (ui/pulse/pulsevisit.js), each word unfolding its moves under it; left,
// Today's moves, newest first; right, one line per repo with main's CI, then the PRs waiting longest. The server writes
// every word (bin/pulse/pageview.py: the status read asks for it with pulse=1, ask()); each read the stream starts
// redraws it (refresh()), and with no read for 90 s it says "not live" (the page reads at least once a minute while
// shown). A click on a line opens its card in the dashboard, in a window of its own (WINDOW, its name): that window is
// never a visit. Narrow, as on the phone, the parts stack in one column (pulse.css). It opens and closes with #pulse
// itself, with a read of its own when the hash brings it. Its top line starts with "‹ Dashboard", the way back: the
// Mac app opens it in its own window (the maintainer, 2026-10-09: "keep it like that, but add a button"); a click
// takes #pulse off the address and the dashboard under it shows as it was, on the tab you had (back()).
const pulsePage = (() => {
  const {html, render} = htmPreact;
  const icon = (width, inner) => html`<svg viewBox="0 0 16 16" stroke-width=${width} aria-hidden="true">${inner}</svg>`;
  const ICONS = {                                      // a move's icon by its shape (pageview.KINDS), the mockup's
    plus: () => icon(1.6, html`<path d="M8 3.5v9M3.5 8h9"/>`),
    commit: () => icon(1.6, html`<circle cx="8" cy="8" r="2.4"/><path d="M1.5 8h4.1M10.4 8h4.1"/>`),
    comment: () => icon(1.6, html`<path d="M3 3.8h10v6.4H7.2L4.4 12.6v-2.4H3V3.8Z"/>`),
    check: () => icon(1.8, html`<path d="M3.5 8.5l3 3 6-7"/>`),
    merge: () => icon(1.6, html`<circle cx="4.5" cy="3.5" r="1.6"/><circle cx="4.5" cy="12.5" r="1.6"/><circle cx="11.5" cy="8" r="1.6"/><path d="M4.5 5.1v5.8M4.5 5.5c0 2.5 2.5 2.5 5.4 2.5"/>`),
    cross: () => icon(1.8, html`<path d="M4.5 4.5l7 7M11.5 4.5l-7 7"/>`),
  };
  const WINDOW = "pr-watch-dashboard";                 // the dashboard's window the clicks open, the same one each time
  const STALE_MS = 90000;                              // no read for this long: not live
  let root = null, opened = "", drawn = null;          // the page's box; the word whose moves show; the last read's words

  const on = () => location.hash === "#pulse";
  const route = link => !link.pr ? encodeURIComponent(link.repo)   // a repo's tab, or a PR's card (#my-prs/… for yours)
    : `${link.mine ? "my-prs/" : ""}${encodeURIComponent(link.repo)}/${link.pr}`;
  const go = link => window.open(api.url("/") + "#" + route(link), WINDOW);
  const key = link => link.repo + (link.pr ? "#" + link.pr : "");

  function Move({row, onOpen}) {                      // icon · "orders #312 approved by you" · "17:31"
    return html`<div class=${"ps-ev " + row.tone} data-link=${key(row.link)} onClick=${() => onOpen(row.link)}>${ICONS[row.icon]()}<div>
      <div class="ps-et">${row.what}${row.who && html` <span class="who">${row.who}</span>`}</div><div class="m">${row.when}</div></div></div>`;
  }
  const dotted = parts => parts.map((part, i) => html`${i ? " · " : ""}<span>${part}</span>`);   // each part whole
  function Line({line, onOpen, children}) {           // "orders" · "main red since 14:02 · 4 open · 1 red"
    return html`<div class="ps-repo" data-link=${key(line.link)} onClick=${() => onOpen(line.link)}><span class="nm">${line.name}</span><span
      class="m">${children}</span></div>`;
  }
  function Part({title, count, empty, children, first}) {
    return html`<section class=${"ps-sec" + (first ? " first" : "")}><div class="ps-sh"><h2>${title}</h2><span class="n">${count}</span></div>
      ${count ? children : html`<div class="ps-none">${empty}</div>`}</section>`;
  }
  function Since({pulse, open, onWord, onOpen}) {     // "Since 09:10 3 new · 5 pushed · …", a word's moves under it
    const word = pulse.words.find(w => w.kind === open);   // its moves: their places in Today
    return html`<section class="ps-sec first" data-part="since"><div class="ps-since"><b>${pulse.sinceText}</b><wbr/>${pulse.words.length
      ? pulse.words.map((w, i) => html`${i > 0 && html`<span class="ps-dot">·</span><wbr/>`}<a class=${(w.tone + (w.kind === open ? " on" : "")).trim()}
          data-word=${w.kind} title=${w.moves.map(at => pulse.today[at].what).join("\n")} onClick=${() => onWord(w.kind)}>${w.text}</a>`)
      : html`<span class="none">nothing moved</span>`}</div>
      ${word && html`<div class="ps-list">${word.moves.map(at => html`<${Move} row=${pulse.today[at]} onOpen=${onOpen}/>`)}</div>`}</section>`;
  }
  function Pulse({pulse, live, open, onWord, onOpen, onBack}) {
    const back = html`<a class="ps-back" href="#" onClick=${onBack}>‹ Dashboard</a>`;   // the way back, in the app too
    const status = pulse && html`<span class=${"ps-live" + (live ? "" : " off")}><i></i>${
      live ? "live" : "not live"} · ${pulse.checked}</span>`;
    const top = html`<div class="ps-top">${back}<h2>Pulse</h2>${status}</div>`;
    if (!pulse) return top;                           // its first read is on its way
    return html`${top}<${Since} pulse=${pulse} open=${open} onWord=${onWord} onOpen=${onOpen}/>
      <div class="ps-cols">
        <div class="ps-col" data-part="today"><${Part} title="Today" count=${pulse.today.length} empty="Nothing moved yet today.">${
          pulse.today.map(row => html`<${Move} row=${row} onOpen=${onOpen}/>`)}<//></div>
        <div class="ps-col">
          <div data-part="repos"><${Part} title="Repos" count=${pulse.repos.length} empty="No repos">${pulse.repos.map(line => html`<${Line} line=${line} onOpen=${onOpen}><span
            class=${line.main.tone}>${line.main.text}</span> · ${dotted(line.rest)}<//>`)}<//></div>
          <div data-part="waiting"><${Part} title="Waiting longest" count=${pulse.waiting.length} empty="Nothing waits">${
            pulse.waiting.map(line => html`<${Line} line=${line} onOpen=${onOpen}>${dotted(line.parts)}<//>`)}<//></div>
        </div>
      </div>`;
  }

  const stay = event => event.preventDefault();       // the gallery's ‹ Dashboard goes nowhere
  const draw = (el, {pulse = null, live = true, open = "", onWord = () => {}, onOpen = () => {}, onBack = stay}) =>
    render(html`<${Pulse} pulse=${pulse} live=${live} open=${open} onWord=${onWord} onOpen=${onOpen}
      onBack=${onBack}/>`, el);
  function paint() {                                   // the last read's words, with the word you opened
    if (!root || !drawn) return;
    draw(root, {pulse: drawn.pulse, live: Date.now() - drawn.at < STALE_MS, open: opened, onOpen: go, onBack: back,
      onWord: kind => { opened = opened === kind ? "" : kind; paint(); }});
  }

  function open(read) {                                // #pulse: the page shows instead of the dashboard; read: now
    if (!root) {
      root = document.createElement("main");
      Object.assign(root, {id: "pulsePage", className: "pulse"}); root.setAttribute("aria-label", "Pulse");
      document.body.appendChild(root);
      draw(root, {onBack: back});
    }
    root.hidden = false; document.body.classList.add("pulse-on");
    if (read) api.get("/api/status", {pulse: 1}).then(refresh).catch(() => {});   // else with the page's next read
  }
  function close() {                                   // true when it was showing
    const was = !!root && !root.hidden;
    if (root) root.hidden = true;
    document.body.classList.remove("pulse-on");
    return was;
  }
  const leave = () => { if (close()) pulseVisit.tell(); };   // the dashboard shows again: a visit
  function back(event) {                               // ‹ Dashboard: #pulse leaves the address, no hashchange: that
    event.preventDefault();                            // would take the dashboard to All, not the tab you had
    history.replaceState(null, "", location.pathname + location.search);
    leave();
  }
  function refresh(state) {                            // after each read of the page that went well: its words
    if (!on() || !root || !state || !state.pulse) return;
    drawn = {pulse: state.pulse, at: Date.now()}; paint();
  }
  const ask = () => on() ? "&pulse=1" : "";            // what the page's read adds to /api/status
  document.addEventListener("DOMContentLoaded", () => { if (on()) open(); });   // its words come with the page's first read
  window.addEventListener("hashchange", () => { if (on()) open(true); else leave(); });   // back: a visit
  setInterval(() => { if (on() && drawn && Date.now() - drawn.at >= STALE_MS) paint(); }, 15000);

  const move = (kind, icon, tone, what, who, when, repo, pr) => ({kind, icon, tone, what, who, when, at: "", link: {repo, pr, mine: false}});
  const line = (name, text, tone, ...rest) => ({name, main: {text, tone}, rest, link: {repo: name, pr: null, mine: false}});
  const wait = (name, pr, ...parts) => ({name, parts, link: {repo: name.split(" ")[0], pr, mine: false}});
  const topWord = (kind, text, moves, tone = "") => ({kind, text, tone, moves});   // the gallery's day, as the mockup's
  const SAMPLE = {sinceText: "Since 09:10", checked: "checked 17:59",
    words: [topWord("new", "3 new", [5, 8]), topWord("pushed", "5 pushed", [3, 6]), topWord("reviewed", "4 reviewed", [4]),
      topWord("merged", "2 merged", [0, 7]), topWord("red", "1 went red", [2], "red")],
    today: [move("merged", "merge", "mg", "billing #89 merged", "by Sam Lee", "17:39 · 20 min ago", "billing", 89),
      move("approved", "check", "ok", "api #312 approved", "by you", "17:31", "api", 312),
      move("red", "cross", "red", "api #309: build failed", "required", "17:12", "api", 309),
      move("pushed", "commit", "", "billing #90: new push", "by you", "16:58", "billing", 90),
      move("reviewed", "comment", "", "web #225 reviewed", "by you", "16:40", "web", 225),
      move("new", "plus", "", "docs #141: new PR", "by Alex Kim", "15:05", "docs", 141),
      move("pushed", "commit", "", "mobile #77: new push", "by Mia Chen", "13:50", "mobile", 77),
      move("merged", "merge", "mg", "api #305 merged", "by Sam Lee", "11:22", "api", 305),
      move("new", "plus", "", "web #225: new PR", "by Alex Kim", "09:41", "web", 225)],
    repos: [line("billing", "main green", "ok", "2 open", "oldest 4 h"), line("api", "main red since 14:02", "red", "4 open", "1 red"),
      line("web", "main green", "ok", "3 open", "oldest 3 d"), line("mobile", "main green", "ok", "1 open", "oldest 1 d"),
      line("docs", "main green", "ok", "nothing open")],
    waiting: [wait("web #225", 225, "author's turn", "no move 3 d"), wait("docs #141", 141, "your turn", "no move 2 d"),
      wait("mobile #77", 77, "author's turn", "no move 1 d")]};
  return Object.assign(part("pulse", {draw, frame: "pulse", states: {
    "a day": {pulse: SAMPLE},
    "a word open": {pulse: SAMPLE, open: "red"},
    "nothing yet": {pulse: {sinceText: "Since 08:00", checked: "no check yet", words: [], today: [], repos: [], waiting: []}},
    "not live": {pulse: SAMPLE, live: false},
  }}), {on, refresh, ask, WINDOW});
})();
