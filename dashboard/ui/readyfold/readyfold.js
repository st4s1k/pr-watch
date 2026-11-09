// ---------- My PRs: the Not ready fold (spec: dev/specs/card-redesign.md, "The fold's rows") ----------
// The maintainer (2026-10-22): "Not ready" followed by one thing it waits for wrongly suggests it'll be ready after that
// one thing; "yes, queue it". Closed, a card says "Not ready · N left before merge" or "Ready to merge · all clear"
// (closed()); opened, that line is a fold under the step bar (html()): one row per thing that is not green, who acts at
// the right (a session's name is its menu), one muted line naming the green points, then a fold of the optional checks
// that failed. bin/myprs/ready.py decides and counts (pr.ready.line: its state, how many are left and its items: the
// points, the handed changes, a refused merge, the approval; the maintainer, 2026-10-27: worked out once, the browser
// only says it); the card's own items (ui/mineitems/) replace its items where they have the thing itself: a finding,
// a comment, a failing check, the conflict, a handed change, a call. Each row is
// ui/mineopen/'s row (a click opens what is wrong in full), its state cell the owner. The page's esc and mineState.
const readyFold = (() => {
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const shut = new Set();                               // the folds you closed: "api#195"
  const SPINNER = '<svg class="spin" width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M8 2a6 6 0 1 0 6 6"/></svg>';   // the page's ICON.spinner; the gallery has none
  const NAMES = ["Review", "comments", "criteria", "waits", "questions", "checks", "your call"];   // ready.py's points 1 to 7, for the green line
  const REFS = {merge: "Merge", change: "Change"};      // a row's label where its point has no name in NAMES
  const WAITING = ["wait", "after", "base", "readers", "fixed", "reviewing", "approval"];   // nobody to act yet: a muted ring
  const SAID = ["go", "afterClosed"];                   // their act is in their body (ui/waitmark/)
  const BODIES = Object.assign({}, mineGroups.BODIES, {
    ended: (pr, i, v) => i.parts.map(part => mineGroups.BODIES.comment(pr, part, v)).join(""),   // the one call row opens to its comments
    wait: pr => waitMark.part(pr), go: pr => waitMark.part(pr), afterClosed: pr => waitMark.part(pr),
    behind: pr => rebaseUi.line(pr) + oneCommit.line(pr), merge: pr => mergeLine.html(pr.merge),
  });
  // a ready.py point that the card has the thing itself for: [the item kind, which of them]
  const OWN = {findings: ["finding", i => !i.call], comments: ["comment", i => !i.call], failing: ["check", i => !i.soft],
    conflict: ["conflict", () => true], calls: [null, i => i.call], change: ["change", () => true]};
  const bare = m => m.say.endsWith(` · ${m.owner}`) ? m.say.slice(0, -(m.owner.length + 3)) : m.say;   // the words without their owner

  function readyRow(m) {                                // a ready.py item as a row: the card's item shape, no body of its own unless BODIES has one
    const owner = m.kind === "fixed" ? "the review" : m.owner, said = m.kind === "fixed" ? m.say.split(" · ")[0] : m.short || bare(m);
    const kind = m.kind === "running" ? "run" : WAITING.includes(m.kind) ? "wait" : "act";
    return {owner, point: m.point, item: {kind: m.kind, id: `${m.kind}-${m.ac || m.say}`, ref: REFS[m.kind] || NAMES[m.point - 1] || m.kind,
      mark: kind, glyph: kind === "run" ? SPINNER : "", severity: "", title: m.owner === "you" && m.act && !SAID.includes(m.kind) ? `${said}: ${m.act}` : said,
      fresh: false, where: "", call: false, word: ""}};
  }
  function callRow(m, found) {                          // Your call with comments open: one row says it, owner You, and opens to the comments (ui/owner/ yours())
    const parts = found.map(x => x.item);
    return {owner: "you", point: m.point, item: {kind: "ended", id: "ended", ref: NAMES[m.point - 1], mark: "act", glyph: "", severity: "", title: bare(m), fresh: false,
      where: "", call: true, word: "", parts, begin: true, link: m.link}};   // link: the open comment on GitHub {text, url}
  }
  function rows(pr, view = ownerUi.view()) {            // [{owner (a ready row's), g (an item's group), point, item}], in the points' order
    const r = pr.ready;
    if (!r) return [];
    const groups = mineOwners.groups(pr, view);
    const own = (kind, keep) => groups.flatMap(g => g.items.filter(i => (!kind || i.kind === kind) && keep(i)).map(item => ({g, item})));
    const yours = ownerUi.yours(pr);
    const sorted = r.line.items.flatMap(m => {
      if (yours && m.kind === "comments") return [];
      if (yours && m.kind === "calls") return [callRow(m, own("comment", i => !i.call))];
      const by = m.kind === "gap" ? own("finding", i => String(i.item.ac) === String(m.ac) && !i.item.where) : [];   // a criterion a finding names is that finding's row only
      const found = by.length ? by.filter(x => !x.item.call) : OWN[m.kind] ? own(...OWN[m.kind]) : [];
      return by.length || found.length ? found.map(x => Object.assign({}, x, {point: m.point})) : [readyRow(m)];
    });
    const seen = new Set(), out = sorted.filter(x => !seen.has(`${x.item.kind}:${x.item.id}`) && seen.add(`${x.item.kind}:${x.item.id}`));   // two ready items may name the same finding or check
    return out;
  }

  // Only a teammate's approval left, with or without checks still running: "Ready for review" (the maintainer, 2026-10-23)
  const words = line => line.state === "review" ? `<b class="rfreview">Ready for review</b><span class="rfrest"> · waits for ${line.checks ? "checks and " : ""}a teammate's approval</span>`
    : line.state === "not" ? `<b class="rfno">Not ready</b><span class="rfrest"> · ${line.left} left before merge</span>`
    : '<b class="rfok">Ready to merge</b><span class="rfrest"> · all clear</span>';
  function closed(pr) {                                       // the closed card's line; "" where the state says it (a review that runs or waits in line)
    return pr.ready && !mineReady.ownLine(pr) ? words(pr.ready.line) : "";
  }

  function ask(pr, item) {                              // Ask › on a row: a finding's title and place over its problem, a comment's author and words, else its title
    const [head, words] = item.kind === "finding" ? [`${item.title} · ${item.where}`, item.item.problem] : item.kind === "comment" ? [item.who, item.words] : [item.title, ""];
    return askRow.html(`${keyOf(pr)} ${item.id}`, head || "", words || "");
  }

  function who(pr, row, view, ctx) {                    // the right column: a session's name is its menu, You has its move for a tooltip; Ask › before either
    const name = row.g ? row.g.who : row.owner, live = row.g ? row.g.live : "", you = row.g ? row.g.key === "you" : row.owner === "you", t = ctx.t;
    const said = live ? `${name} · ${live}` : name;
    const told = row.g ? row.g.told : !!t && !!t.name && row.owner === mineSay.short(t.name, pr.repo);
    const clock = ((row.item.clock || {}).text);
    if (told && t) {
      const title = [tellingUi.hover(t), ...(ctx.told ? ctx.told.facts : []), clock, ...(pr.live || []).map(one => one.text)].filter(Boolean).join(" · ");
      return `<span class="mostate rfwho" title="${esc(said)}">${ask(pr, row.item)}<b class="mmwho blue" data-fold-pick="${esc(keyOf(pr))}" data-fold-name="${esc(name)}" data-fold-id="${esc(t.session || "")}" data-fold-words="${esc(live)}" title="${esc(title)}">${esc(name)}</b></span>`;
    }
    const why = you ? mineMove.why(pr, mineState(pr), view) : "";
    if (row.item.begin) return `<span class="mostate rfwho rfcall" title="${esc(why || said)}"><span class="owneracts">${ownerUi.start(pr, view)}</span>${ask(pr, row.item)}You</span>`;   // Start a fix session beside the ›
    const other = row.g && row.g.key.startsWith("s:");   // another session: its link
    return `<span class="mostate rfwho" title="${esc(why || said)}">${you ? ask(pr, row.item) + "You" : other ? sessionLink.text({id: row.g.id, name, words: live}) : esc(name)}</span>`;
  }
  function green(pr, list) {                            // the points with nothing open, named once
    const open = new Set([...list.map(x => x.point), ...pr.ready.missing.map(m => m.point)]);
    const names = NAMES.filter((name, n) => !open.has(n + 1) && !(n === 5 && mineOwners.notRequired(pr).length));
    return names.length ? `<p class="rfgreen">${esc(names.join(", ").replace(/^./, c => c.toUpperCase()))}: clear</p>` : "";
  }
  function optional(pr, view) {                         // the failed checks nothing requires, a fold of their own
    const soft = mineOwners.notRequired(pr), n = soft.length;
    return n ? mineGroups.fold(`soft ${keyOf(pr)}`, `${n} optional check${n === 1 ? "" : "s"} failed · ${(pr.ci || {}).passed || 0} passed`,
      soft.map(i => mineGroups.row(pr, i, BODIES, view, '<span class="mostate">not required</span>')).join(""), "mofold rfsoft") : "";
  }

  function html(pr, view = ownerUi.view()) {           // "" while the server has not said
    if (!pr.ready) return "";
    const list = rows(pr, view), key = keyOf(pr), t = (pr.thread || {}).tell || null, ctx = {t, told: mineOwners.groups(pr, view).find(g => g.told)};
    const heads = (pr.ready.headsUp || []).map(h => `<p class="mrheads">Heads-up: ${esc(h)}</p>`).join("");   // a doc lag: no point
    const line = pr.ready.line;
    if (line.state === "ready") return `<div class="rfold ok">${caretUi.html(false)}${words(line)}</div>${heads}${optional(pr, view)}`;
    return `<details class="rfold${line.state === "review" ? " review" : ""}" data-rfold="${esc(key)}"${shut.has(key) ? "" : " open"}><summary>${words(line)}</summary>`
      + list.map(row => mineGroups.row(pr, Object.assign(row.item, {owner: row.item.owner || null}), BODIES, view, who(pr, row, view, ctx))).join("")
      + green(pr, list) + heads + optional(pr, view) + "</details>";
  }

  function mount(root, prs, view = ownerUi.view()) {   // a session's name as its menu, after the cards are drawn
    root.querySelectorAll("[data-fold-pick]").forEach(el => {
      const pr = prs.find(p => keyOf(p) === el.dataset.foldPick), t = pr && (pr.thread || {}).tell;
      if (!t) return;
      const {foldId: id, foldWords: words, foldName: name} = el.dataset, title = el.title;   // the name from its attribute: the text is the drawn link, redrawn in place
      el.textContent = "";
      htmPreact.render(tellingUi.picker(t, view.local, (what, one) => tellingUi.tell(pr, what, one))({name, words, title, id}), el);
    });
  }
  const bind = root => root.querySelectorAll("details[data-rfold]").forEach(d =>   // a closed fold stays closed through a redraw
    d.ontoggle = () => d.open ? shut.delete(d.dataset.rfold) : shut.add(d.dataset.rfold));

  return {rows, closed, html, mount, bind};
})();
