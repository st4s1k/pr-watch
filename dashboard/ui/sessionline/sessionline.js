// ---------- a card's review session: its facts on one line, its buttons for the card's bar (ui/cardbar/) ----------
// A session the watcher started for the PR (pr.background): asking, done and open for questions until 15:40, its model,
// who claimed the pass; then Go first (paused) and Stop for the bar, Open terminal and End session for its ⋯ menu. One
// that has closed (pr.past, this Mac only): when it was and how it ended; Reopen terminal (with its memory) and Export
// for the menu, or why there is nothing to reopen. On a PR row automatic review handles, the last review's result
// follows the review's own words, in its tone (stageLine.result(): "2 findings" amber, "Nothing found" green, "stopped
// early" red): "review of f467d3f · yesterday 20:02 · 2 findings"; on an opened card of others' PRs the review line (ui/reviewline/)
// says them, so facts(…, quiet) leaves that out. The page's esc, when, LOCAL_PAGE and queueRow.
const sessionLine = (() => {
  const DOT = '<span class="dot" aria-hidden="true">·</span>';
  const line = parts => parts.some(Boolean) ? `<div class="bgline">${parts.filter(Boolean).join(DOT)}</div>` : "";
  const result = res => `<span class="result ${res.tone}">${esc(res.words)}</span>`;   // in its tone (sessionline.css)
  // muted words; res: the last review's result, joined to them as one run of text ("yesterday 20:02 · 2 findings")
  const meta = (text, title, res = null) => `<span class="meta"${title ? ` title="${esc(title)}"` : ""}>${esc(text)}${res ? " · " + result(res) : ""}</span>`;
  const keyOf = pr => `${esc(pr.repo)}#${pr.number}`;

  const END_TIP = "The review is done; this ends its session early. Nothing changes on GitHub.";
  const endButton = (key, cls = "linkbtn") =>          // a done review's open session (card, panel row); "Close" read like closing the PR
    `<button class="${cls}" data-bg="${key}" data-bg-act="review-close" title="${END_TIP}">End session</button>`;
  const done = pr => !pr.claim && (pr.background ? pr.background.phase !== "reviewing" : !!(pr.past && pr.past.open));   // a recheck (a claim): Stop
  const claim = pr =>                                  // "by session 35fba710", the full id on hover
    meta(`by session ${pr.claim.session.slice(0, 8)}`, `Session ${pr.claim.session} claimed this pass at ${when(pr.claim.at)}`);

  const tipOf = b => `${b.attach} in a terminal opens it`   // its tmux name: Open terminal's hover; paused: no limit
    + (b.phase === "reviewing" && b.endsAt ? `; stopped at ${when(b.endsAt)} if still running` : "");
  const asking = b => LOCAL_PAGE ? `open the terminal to answer (tmux ${b.name})` : `open it to answer: ${b.attach}`;
  const until = b => b.owes ? "until it answers your session" : `for questions until ${when(b.closesAt)}`;
  const model = b => b.model && meta(b.model, "The model it runs with: Settings → Reviews, Model per review");
  const pastHead = (p, said) => p.head && String(p.head).slice(0, 7) !== said ? `review of ${p.head} · ` : "";
  const NOTHING = "Open terminal starts a closed review session again only while Claude Code still has it and its folder can be made again";

  // the line under the title, no button; said: the head it names; res: the last review's {tone, words}, or null;
  // quiet: the review line says the result and the past review's head and time (ui/reviewline/), so they stay out here
  function factList(pr, said = "", res = null, quiet = false) {   // facts() as a list of HTML: the running card's meta line joins them
    const b = pr.background, p = pr.past, shown = quiet ? null : res;
    if (b) {
      const running = b.phase === "reviewing";
      const endWord = res && res.tone === "red" ? "ended" : "done";   // stopped early: not "done"
      const what = running && b.asking ? asking(b) : running ? "" : `review ${endWord} · open ${until(b)}`;
      return [what && meta(what, tipOf(b), shown), model(b), pr.claim && claim(pr)];
    }
    if (!p || !LOCAL_PAGE) return [shown && result(shown)];   // the phone: the result alone
    return [!quiet && meta(`${pastHead(p, said)}${when(p.at)}`, "", shown), p.ended && !p.open && meta(p.ended),
      p.why && meta(`Nothing to reopen: ${p.why}`, NOTHING)];
  }
  const facts = (pr, said, res, quiet) => line(factList(pr, said, res, quiet));

  // the same, short, for a My PRs card's review line (ui/mineparts/): {facts, notes}, each a list of HTML. facts go
  // on the line (the model, "questions until 14:41", who claimed it), notes above it ("review done", but not when the
  // line says it: reviewed, "✓ Reviewed in 6 min")
  function brief(pr, said = "", reviewed = false) {
    const b = pr.background, p = pr.past;
    if (b) {
      const running = b.phase === "reviewing", open = b.owes ? `open ${until(b)}` : `questions until ${when(b.closesAt)}`;
      return {facts: [model(b), running ? b.asking && meta(asking(b), tipOf(b)) : meta(open, tipOf(b)), pr.claim && claim(pr)].filter(Boolean),
        notes: running || reviewed ? [] : [meta("review done")]};
    }
    if (!p || !LOCAL_PAGE) return {facts: [], notes: []};
    return {facts: [meta(`${pastHead(p, said)}${when(p.at)}`), p.ended && !p.open && meta(p.ended)].filter(Boolean),
      notes: p.why ? [meta(`Nothing to reopen: ${p.why}`, NOTHING)] : []};
  }

  function buttons(pr) {                                // {main, more}: the bar's own buttons, and its ⋯ menu's
    const b = pr.background, p = pr.past, key = keyOf(pr);
    if (b) {
      const running = b.phase === "reviewing";
      const stop = `<button class="linkbtn stop" data-bg="${key}" data-bg-act="review-stop" title="End this review now: its session closes, its claim and its lock come off${running && b.endsAt ? ` (it stops by itself at ${esc(when(b.endsAt))})` : ""}">Stop</button>`;
      return {main: queueRow.cardGo(pr) + (done(pr) ? "" : stop),   // paused: Go first
        more: [LOCAL_PAGE && `<button class="linkbtn" data-term="${key}" data-term-name="${esc(b.name)}" title="Open the review's terminal: tmux ${esc(b.name)} (${esc(b.attach)} in a terminal opens it too). Type into it, answer its questions and permission prompts; Close leaves it running">Open terminal</button>`,
          done(pr) && endButton(key)]};
    }
    if (!p || !LOCAL_PAGE || p.why) return {main: "", more: []};
    return {main: "", more: [p.open
      ? `<button class="linkbtn" data-term="${key}" title="The review session reopened from ${esc(when(p.at))}: type into it; Close leaves it running">Open terminal</button>`
      : `<button class="linkbtn" data-term="${key}" title="Its session from ${esc(when(p.at))} has closed: opens it again with its memory, in its own folder. A new head always gets a new review">Reopen terminal</button>`,
    `<button class="linkbtn" data-export="${key}" data-session="${esc(p.session || "")}" title="Save this session's whole history as one Markdown file, shown in Finder">Export</button>`,
    p.open && endButton(key)]};
  }

  return {facts, factList, brief, buttons, claim, done, endButton, END_TIP};
})();
