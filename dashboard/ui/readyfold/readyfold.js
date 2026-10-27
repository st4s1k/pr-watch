// ---------- My PRs: the Not ready fold (spec: dev/specs/card-redesign.md, "The fold's rows") ----------
// The maintainer (2026-10-22): "Not ready" followed by one thing it waits for wrongly suggests it'll be ready after that
// one thing; "yes, queue it". Closed, a card says "Not ready · N left before merge" or "Ready to merge · all clear"
// (closed()); opened, that line is a fold under the step bar (html()): one row per thing that is not green, who acts at
// the right (a session's name is its menu), one muted line naming the green points, then a fold of the optional checks
// that failed. bin/myprs/ready.py still decides (pr.ready); the card's own items (ui/mineitems/) replace its counts
// where they have the thing itself: a finding, a comment, a failing check, the conflict, a call. Each row is
// ui/mineopen/'s row (a click opens what is wrong in full), its state cell the owner. The page's esc and mineState.
const readyFold = (() => {
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const shut = new Set();                               // the folds you closed: "api#195"
  const SPINNER = '<svg class="spin" width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M8 2a6 6 0 1 0 6 6"/></svg>';   // the page's ICON.spinner; the gallery has none
  const NAMES = ["Review", "comments", "criteria", "waits", "questions", "checks", "your call"];   // ready.py's points 1 to 7, for the green line
  const WAITING = ["wait", "after", "base", "readers", "fixed", "reviewing", "approval"];   // nobody to act yet: a muted ring
  const SAID = ["go", "afterClosed"];                   // their act is in their body (ui/waitmark/)
  const BODIES = Object.assign({}, mineGroups.BODIES, {
    wait: pr => waitMark.part(pr), go: pr => waitMark.part(pr), afterClosed: pr => waitMark.part(pr),
    behind: pr => rebaseUi.line(pr) + oneCommit.line(pr), merge: pr => mergeLine.html(pr.merge),
  });
  // a ready.py point that the card has the thing itself for: [the item kind, which of them]
  const OWN = {findings: ["finding", i => !i.call], comments: ["comment", i => !i.call], failing: ["check", i => !i.soft],
    conflict: ["conflict", () => true], calls: [null, i => i.call]};
  const bare = m => m.say.endsWith(` · ${m.owner}`) ? m.say.slice(0, -(m.owner.length + 3)) : m.say;   // the words without their owner

  function readyRow(m) {                                // a ready.py item as a row: the card's item shape, no body of its own unless BODIES has one
    const owner = m.kind === "fixed" ? "the review" : m.owner, said = m.kind === "fixed" ? m.say.split(" · ")[0] : bare(m);
    const kind = m.kind === "running" ? "run" : WAITING.includes(m.kind) ? "wait" : "act";
    return {owner, point: m.point, item: {kind: m.kind, id: `${m.kind}-${m.ac || m.say}`, ref: NAMES[m.point - 1] || m.kind,
      mark: kind, glyph: kind === "run" ? SPINNER : "", severity: "", title: m.owner === "you" && m.act && !SAID.includes(m.kind) ? `${said}: ${m.act}` : said,
      fresh: false, where: "", call: false, word: ""}};
  }
  function rows(pr, view = ownerUi.view()) {            // [{owner (a ready row's), g (an item's group), point, item}], in the points' order
    const r = pr.ready;
    if (!r) return [];
    const groups = mineOwners.groups(pr, view);
    const own = (kind, keep) => groups.flatMap(g => g.items.filter(i => (!kind || i.kind === kind) && keep(i)).map(item => ({g, item})));
    const sorted = [...r.missing].sort((a, b) => a.point - b.point).flatMap(m => {
      const by = m.kind === "gap" ? own("finding", i => String(i.item.ac) === String(m.ac) && !i.item.where) : [];   // a criterion a finding names is that finding's row only
      const found = by.length ? by.filter(x => !x.item.call) : OWN[m.kind] ? own(...OWN[m.kind]) : [];
      return by.length || found.length ? found.map(x => Object.assign({}, x, {point: m.point})) : [readyRow(m)];
    });
    const seen = new Set(), out = sorted.filter(x => !seen.has(`${x.item.kind}:${x.item.id}`) && seen.add(`${x.item.kind}:${x.item.id}`));   // two ready items may name the same finding or check
    const merge = pr.merge && ["refused", "blocked"].includes(pr.merge.kind) ? [{owner: "GitHub", point: 9, item: {kind: "merge", id: "merge", ref: "Merge",
      mark: "act", glyph: "", severity: "", title: pr.merge.text, fresh: false, where: "", call: false, word: ""}}] : [];
    const approval = r.approval ? [] : [readyRow({kind: "approval", say: "an approval", owner: "a teammate", point: 10})];
    return [...out, ...own("change", () => true).map(x => Object.assign(x, {point: 8})), ...merge, ...approval];
  }

  // Only a teammate's approval left, with or without checks still running: "Ready for review" (the maintainer, 2026-10-23)
  function review(list) {
    const approvals = list.filter(x => x.item.kind === "approval").length;
    return approvals && list.every(x => ["approval", "running"].includes(x.item.kind)) ? {approvals, checks: list.some(x => x.item.kind === "running")} : null;
  }
  const status = (pr, view) => { if (!pr.ready) return null; const list = rows(pr, view); return {n: list.length, review: review(list)}; };
  const waitsFor = r => `waits for ${r.checks ? "checks and " : ""}${r.approvals > 1 ? `${r.approvals} approvals` : "a teammate's approval"}`;
  const words = (n, r) => r ? `<b class="rfreview">Ready for review</b><span class="rfrest"> · ${waitsFor(r)}</span>`
    : n ? `<b class="rfno">Not ready</b><span class="rfrest"> · ${n} left before merge</span>`
    : '<b class="rfok">Ready to merge</b><span class="rfrest"> · all clear</span>';
  function closed(pr, view) {                                 // the closed card's line; "" where the state says it (a review that runs or waits in line)
    const s = status(pr, view);
    return s && !mineReady.ownLine(pr) ? words(s.n, s.review) : "";
  }

  function ask(pr, item) {                              // Ask › on a row: a finding's title and place over its problem, a comment's author and words, else its title
    const [head, words] = item.kind === "finding" ? [`${item.title} · ${item.where}`, item.item.problem] : item.kind === "comment" ? [item.who, item.words] : [item.title, ""];
    return askRow.html(`${keyOf(pr)} ${item.id}`, head || "", words || "", "fold");
  }

  function who(pr, row, view, ctx) {                    // the right column: a session's name is its menu, You has its move for a tooltip; Ask › before either
    const name = row.g ? (row.g.live ? `${row.g.who} · ${row.g.live}` : row.g.who) : row.owner, you = row.g ? row.g.key === "you" : row.owner === "you", t = ctx.t;
    const told = row.g ? row.g.told : !!t && !!t.name && row.owner === mineSay.short(t.name, pr.repo);
    const clock = ((row.item.clock || {}).text);
    if (told && t) {
      const title = [tellingUi.hover(t), ...(ctx.told ? ctx.told.facts : []), clock, ...(pr.live || []).map(one => one.text)].filter(Boolean).join(" · ");
      return `<span class="mostate rfwho">${ask(pr, row.item)}<b class="mmwho blue" data-fold-pick="${esc(keyOf(pr))}" title="${esc(title)}">${esc(name)}</b></span>`;
    }
    const why = you ? mineMove.why(pr, mineState(pr), view) : "";
    return `<span class="mostate rfwho"${why ? ` title="${esc(why)}"` : ""}>${you ? ask(pr, row.item) + "You" : esc(name)}</span>`;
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
    if (!list.length) return `<div class="rfold ok">${caretUi.html(false)}${words(0)}</div>${heads}${optional(pr, view)}`;
    return `<details class="rfold${review(list) ? " review" : ""}" data-rfold="${esc(key)}"${shut.has(key) ? "" : " open"}><summary>${words(list.length, review(list))}</summary>`
      + list.map(row => mineGroups.row(pr, Object.assign(row.item, {owner: row.item.owner || null}), BODIES, view, who(pr, row, view, ctx))).join("")
      + green(pr, list) + heads + optional(pr, view) + "</details>";
  }

  function mount(root, prs, view = ownerUi.view()) {   // a session's name as its menu, after the cards are drawn
    root.querySelectorAll("[data-fold-pick]").forEach(el => {
      const pr = prs.find(p => keyOf(p) === el.dataset.foldPick), t = pr && (pr.thread || {}).tell;
      if (!t) return;
      const text = el.textContent, title = el.title;
      el.textContent = "";
      htmPreact.render(tellingUi.picker(t, view.local, (what, one) => tellingUi.tell(pr, what, one))(text, title), el);
    });
  }
  const bind = root => root.querySelectorAll("details[data-rfold]").forEach(d =>   // a closed fold stays closed through a redraw
    d.ontoggle = () => d.open ? shut.delete(d.dataset.rfold) : shut.add(d.dataset.rfold));

  return {rows, status, closed, html, mount, bind};
})();
