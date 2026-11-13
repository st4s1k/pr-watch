// ---------- My PRs: the Not ready fold (spec: dev/specs/card-redesign.md, "The fold's rows") ----------
// The maintainer (2026-10-22): "Not ready" followed by one thing it waits for wrongly suggests it'll be ready after that
// one thing; "yes, queue it". Closed, a card says "Not ready · N left before merge" or "Ready to merge · all clear"
// (closed()); opened, that line is a fold under the step bar: one row per thing that is not green, who acts at the right
// (a session's name is its menu), one muted line naming the green points, then a fold of the optional checks that
// failed. prw works the fold out (pr.mineFold: crates/features/cards/src/minefold.rs, the ready check's points and the
// card's own items grouped by their owner) and draws it (crates/features/pages/templates/mine_fold.html, in the card of
// GET /my-prs); the page only fills what a row opens to (fill(): BODIES, each the item in full: ui/mineopen/'s rows,
// the page's parts) and a "You" cell's tooltip (you()), and draws a session's name as its menu (mount()). Whether the
// fold, its optional checks and a row are open is prw's too (bind(): a press is sent, prw keeps it). html() draws
// pr.mineFold as the template does, for the tour's sample only: keep both alike. The page's esc and mineState.
const readyFold = (() => {
  const SPINNER = '<svg class="spin" width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M8 2a6 6 0 1 0 6 6"/></svg>';   // the page's ICON.spinner; the gallery has none
  const BODIES = Object.assign({}, mineGroups.BODIES, {
    ended: (pr, i, v) => i.parts.map(part => mineGroups.BODIES.comment(pr, part, v)).join(""),   // the one call row opens to its comments
    wait: pr => waitMark.part(pr), go: pr => waitMark.part(pr), afterClosed: pr => waitMark.part(pr),
    behind: pr => rebaseUi.line(pr) + oneCommit.line(pr), merge: pr => mergeLine.html(pr.merge),
  });

  // Only a teammate's approval left, with or without checks still running: "Ready for review" (the maintainer, 2026-10-23)
  const words = line => line.state === "review" ? `<b class="rfreview">Ready for review</b><span class="rfrest"> · waits for ${line.checks ? "checks and " : ""}a teammate's approval</span>`
    : line.state === "not" ? `<b class="rfno">Not ready</b><span class="rfrest"> · ${line.left} left before merge</span>`
    : '<b class="rfok">Ready to merge</b><span class="rfrest"> · all clear</span>';
  function closed(pr) {                                       // the closed card's line; "" where the state says it (a review that runs or waits in line)
    return pr.ready && !mineReady.ownLine(pr) ? words(pr.ready.line) : "";
  }

  // what a row opens to: the item in full, written where prw left its body empty. A row prw drew that this older status
  // does not hold yet stays empty until the next status (its body would throw).
  function fill(card, pr, view = ownerUi.view()) {
    const named = mineItems.named(pr), calls = mineItems.open(pr).filter(i => i.kind === "comment" && !i.call);
    card.querySelectorAll("[data-mobody-kind]").forEach(el => {
      const {mobodyKind: kind, mobodyId: id} = el.dataset, body = BODIES[kind];
      if (!body) return;
      const item = kind === "ended" ? {parts: calls} : named.find(i => i.kind === kind && i.id === id) || (kind in mineGroups.BODIES ? null : {kind, id});
      if (item) el.innerHTML = body(pr, item, view);   // the points' rows (wait, merge, ...) read no item
    });
  }
  function you(card, pr) {                              // the tooltip of "You": its move in words ("you stopped telling API-12.")
    const why = card.querySelector("[data-fold-you]") ? mineMove.why(pr, mineState(pr)) : "";
    if (why) card.querySelectorAll("[data-fold-you]").forEach(el => { el.title = why; });
  }

  // the fold as the template writes it (the tour's sample): no part names, so a press in it keeps nothing
  const mark = r => r.kind === "finding" ? `<span class="momk ${esc(r.mark)}" tabindex="0" role="img" aria-label="${esc(r.tip)}" title="${esc(r.tip)}" data-tip="${esc(r.tip)}"></span>`
    : `<span class="momk ${esc(r.mark)}" aria-hidden="true">${r.glyph === "spin" ? SPINNER : ""}</span>`;
  const start = (o, key, local) => !local || !o.start ? "" : o.holds ? `<span>${esc(o.holds)} holds it</span>`
    : `<button class="olink" data-owner-do="start" data-owner="${esc(key)}" data-ids="" title="PR Watch starts a fix session for this PR now">Start a fix session</button>`;
  const ask = a => askRow.html(a.id, a.head, a.words);
  const OWNERS = {                                      // by the owner's kind
    told: (o, key) => `<span class="mostate rfwho" title="${esc(o.said)}">${ask(o.ask)}<b class="mmwho blue" data-fold-pick="${esc(key)}" data-fold-name="${esc(o.name)}" data-fold-id="${
      esc(o.id)}" data-fold-words="${esc(o.live)}" title="${esc(o.title)}">${esc(o.name)}</b></span>`,
    call: (o, key, local) => `<span class="mostate rfwho rfcall" title="${esc(o.said)}" data-fold-you><span class="owneracts">${start(o, key, local)}</span>${ask(o.ask)}You</span>`,
    you: o => `<span class="mostate rfwho" title="${esc(o.said)}" data-fold-you>${ask(o.ask)}You</span>`,
    session: o => `<span class="mostate rfwho" title="${esc(o.said)}">${sessionLink.text({id: o.id, name: o.name, words: o.live})}</span>`,
    soft: () => '<span class="mostate">not required</span>',
    plain: o => `<span class="mostate rfwho" title="${esc(o.said)}">${esc(o.name)}</span>`,
  };
  function row(r, key, local) {
    const title = (r.who ? `<span class="mowho">${esc(r.who)}:</span> <span class="motitle">${esc(r.words)}</span>` : `<span class="motitle">${esc(r.title)}</span>`)
      + (r.link ? ` <a class="molink" href="${esc(r.link.url)}" target="_blank" rel="noopener">${esc(r.link.text)}</a>` : "");
    return `<div class="moitem" data-moitem="${esc(`${key} ${r.id}`)}"><div class="morow">${mark(r)}<span class="motext">${title}${
      r.fresh ? '<span class="monew">new</span>' : ""}${r.existing ? '<span class="monew">Already there</span>' : ""}</span>${OWNERS[r.owner.kind](r.owner, key, local)}${
      r.body ? `<button type="button" class="moopen" aria-expanded="${!!r.open}" aria-label="${esc(`${r.ref} ${r.title}`)}">${caretUi.html(!!r.open)}</button>` : "<span></span>"}</div>`
      + `<div class="mobody" data-mobody-kind="${esc(r.kind)}" data-mobody-id="${esc(r.id)}"${r.open ? "" : " hidden"}></div></div>`;
  }
  function html(pr, local = LOCAL_PAGE) {              // "" while the server has not said
    const f = pr.mineFold;
    if (!f) return "";
    const key = `${pr.repo}#${pr.number}`, rows = list => list.map(r => row(r, key, local)).join("");
    const heads = f.heads.map(h => `<p class="mrheads">Heads-up: ${esc(h)}</p>`).join("");
    const soft = f.soft ? `<details class="mofold rfsoft"${f.soft.open ? " open" : ""}><summary>${esc(f.soft.summary)}</summary>${rows(f.soft.rows)}</details>` : "";
    if (f.line.state === "ready") return `<div class="rfold ok">${caretUi.html(false)}${words(f.line)}</div>${heads}${soft}`;
    return `<details class="rfold${f.line.state === "review" ? " review" : ""}"${f.open === false ? "" : " open"}><summary>${words(f.line)}</summary>${rows(f.rows)}${
      f.green ? `<p class="rfgreen">${esc(f.green)}</p>` : ""}${heads}${soft}</details>`;
  }

  function mount(root, prs, view = ownerUi.view()) {   // a session's name as its menu, after the cards are drawn
    root.querySelectorAll("[data-fold-pick]").forEach(el => {
      const pr = prs.find(p => `${p.repo}#${p.number}` === el.dataset.foldPick), t = pr && (pr.thread || {}).tell;
      if (!t) return;
      const {foldId: id, foldWords: words, foldName: name} = el.dataset, title = el.title;   // the name from its attribute: the text is the drawn link, redrawn in place
      el.textContent = "";
      htmPreact.render(tellingUi.picker(t, view.local, (what, one) => tellingUi.tell(pr, what, one))({name, words, title, id}), el);
    });
  }
  // a press on a fold's summary says the state it gives (the click's default has not run yet): prw keeps it and answers
  const bind = root => root.querySelectorAll("details[data-mine-part]").forEach(d => {
    d.querySelector(":scope > summary").onclick = () => mineBand.fold(d.closest(".minecard").dataset.key, !d.open, d.dataset.minePart);
  });

  return {closed, html, fill, you, mount, bind};
})();
