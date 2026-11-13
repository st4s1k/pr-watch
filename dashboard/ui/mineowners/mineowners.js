// ---------- My PRs: the open items of a card, grouped by who owns them ----------
// The maintainer, 2026-10-10, on #195's card: "hard to read, a lot of text, little structure", then "now looks
// better" to specs/mycard-owners-accepted.png. Each open item (ui/mineitems/) goes to its owner's group, the first of
// GROUPS that holds: your call goes to You; a session's answer (thread.rs's owners: stuck, approval, not mine, on it,
// sent, by its full id) to that session, by its short name; the review stuck to The review; nobody to tell it to, to No session (while
// Auto-fix waits its 10 minutes: "fix session starts at 11:54"); a
// finding, a comment, a handed change or the conflict (once Solve handed it) with no answer yet to the session that
// lives on the PR (pr.live, ownerUi.noSession()), else to No session when none lives; to the session told
// (pr.thread.tell) while it takes them; a conflict Solve handed to a session not up yet to that session; the rest (a failing check nobody
// has, a conflict nobody was handed) to You; the conflict of a PR whose base PR merged, while the ready row names PR Watch (bin/myprs/ready.py), to PR Watch. A group's tone and head words come from its most urgent owner
// (KINDS, in that order): "told 23:10 · no answer" (red), "on it 3 min" (blue); with none, what the session told
// was last sent. The session told heads its group with what the card's Session part said (how it got the PR, why
// its message did not reach it; the others on the ticket: tellingUi.also()). A row whose clock differs from its
// head's says its own ("stuck 22 min"). Groups come red first, then amber (You first), then blue. A view gives
// {when, seconds, span}, the page's own unless given (ownerUi.view()). A failing check that is not required is no
// group's: notRequired() lists them for plain rows under the groups (the maintainer, 2026-10-19, on a "You" that held only two: "what
// am I supposed to do"). An item told to a session whose send failed stays in its group, its head saying when PR Watch
// sends again (told.retryAt).
const mineOwners = (() => {
  const minutes = (o, v) => `${ownerUi.minutes(v, o.since)} min`;
  const onIt = (o, v) => `on it ${v.span(v.seconds(o.since))}`;
  const KINDS = {                                       // an owner's kind: its tone, its group's words, a row's own clock
    stuck: {tone: "red", head: (o, v) => `told ${v.when(o.since)} · no answer`, clock: (o, v) => `stuck ${minutes(o, v)}`},
    "review stuck": {tone: "red", head: (o, v) => `asked ${v.when(o.since)} · no answer`, clock: (o, v) => `stuck ${minutes(o, v)}`},
    approval: {tone: "amber", head: () => "waits for your approval in its window", clock: () => "waits for your approval"},
    "not mine": {tone: "amber", head: (o, v) => `says not mine, ${v.when(o.at)}`, clock: () => "says not mine"},
    waits: {tone: "amber", head: () => "waits for a session", clock: () => ""},
    "on it": {tone: "blue", head: onIt, clock: onIt},
    sent: {tone: "blue", head: (o, v) => `told ${v.when(o.at)}`, clock: (o, v) => `told ${v.when(o.at)}`},
    holds: {tone: "blue", head: (o, v) => `held by ${o.who}${o.since ? `, since ${v.when(o.since)}` : ""}`,      // your own session holds the ticket: its round, until it stays silent for 10 min
      clock: (o, v) => o.told ? `told ${v.when(o.told)}${o.answered ? "" : " · no answer"}` : ""},
  };
  const URGENT = Object.keys(KINDS);
  const RANK = {red: 0, amber: 1, blue: 2};
  const TAKES = ["telling", "started", "no messaging"];  // the session told takes the open items in these states
  const SESSION = ["stuck", "approval", "not mine", "on it", "sent", "holds"];   // a session's answers: in its group, by its name

  const WORK = ["finding", "comment", "change"];       // what a session takes
  const YOU = () => ({key: "you", who: "You", tone: "amber"});
  const session = (who, c, id = who) => ({key: `s:${who}`, who, id, told: who === c.name});   // id: the session's own, for its link
  const GROUPS = [                                      // [holds(item, owner, c), its group(item, owner, c)]: the first that holds
    [i => i.call, YOU],
    [(i, o) => o && SESSION.includes(o.kind) && o.who, (i, o, c) => session(mineSay.short(o.who, c.repo), c, o.who)],
    [(i, o) => o && o.kind === "review stuck", () => ({key: "review", who: "The review"})],
    [(i, o) => o && o.kind === "waits", (i, o, c) => ({key: "nobody", who: c.nobody})],
    [(i, o, c) => !o && c.live && (WORK.includes(i.kind) || i.kind === "conflict" && c.solver), (i, o, c) => session(c.live, c, c.liveId)],
    [(i, o, c) => !o && c.none && (WORK.includes(i.kind) || i.kind === "conflict" && c.solver), (i, o, c) => ({key: "nobody", who: c.nobody, tone: "amber"})],
    [(i, o, c) => !o && c.takes && WORK.includes(i.kind), (i, o, c) => session(c.name, c, c.id)],
    [(i, o, c) => !o && i.kind === "conflict" && c.solver, (i, o, c) => session(c.solver, c, c.solverId)],   // handed, its session not up yet
    [(i, o) => !o && i.kind === "change", (i, o, c) => ({key: "nobody", who: c.nobody, tone: "amber"})],   // as one that waits
    [(i, o, c) => !o && i.kind === "conflict" && c.watch, () => ({key: "prwatch", who: "PR Watch", tone: "blue"})],   // its base PR merged: PR Watch's move
    [() => true, YOU],
  ];

  function toldWords(t, v) {                            // the session told, with no answer on any item yet
    return tellingUi.untold(t) ? [tellingUi.status(t), t.told.retryAt && `PR Watch sends again at ${v.when(t.told.retryAt)}`].filter(Boolean).join(" · ") : t.told ? `told ${v.when(t.told.at)}`
      : t.state === "no messaging" ? `at its next prompt on ${t.branch}` : "gets them next";
  }
  function head(g, t, v) {                              // its tone, its words, the session's facts, its row clock
    const lead = g.items.map(i => i.owner).filter(o => o && KINDS[o.kind]).sort((a, b) => URGENT.indexOf(a.kind) - URGENT.indexOf(b.kind))[0];
    const words = lead ? KINDS[lead.kind].head(lead, v) : g.told ? toldWords(t, v) : "";
    const tone = lead ? KINDS[lead.kind].tone : g.tone || (tellingUi.untold(t) ? "amber" : "blue");
    const facts = [words, ...g.told ? tellingUi.facts(t, v, /\btold\b/.test(words)) : []].filter(Boolean);
    return {tone, facts, also: g.told ? tellingUi.also(t) : null, clock: lead ? KINDS[lead.kind].clock(lead, v) : "",
      since: lead && lead.kind === "on it" ? lead.since : null};
  }
  function clocked(i, lead, v) {                        // a row's own clock when it differs from its group's
    const kind = i.owner && KINDS[i.owner.kind], text = kind ? kind.clock(i.owner, v) : "";
    return text && text !== lead ? {text, tone: kind.tone, since: i.owner.kind === "on it" ? i.owner.since : null} : null;
  }

  const liveWords = (line, v) => [line.doing, line.busy ? [line.now, line.nowSince && v.span(v.seconds(line.nowSince))].filter(Boolean).join(" · ") : "idle"].filter(Boolean).join(" · ");

  function groups(pr, view = ownerUi.view()) {         // [{key, who, tone, told, facts, also, items: [item + {owner, clock}]}]
    const t = (pr.thread || {}).tell || null, owners = (pr.thread || {}).owners || {};
    const c = {repo: pr.repo, name: t && t.name ? mineSay.short(t.name, pr.repo) : "", id: t && t.session, takes: !!t && !!t.name && (TAKES.includes(t.state) || tellingUi.untold(t)),
      nobody: t && t.startsAt ? ownerUi.starts(t, view).replace(/^f/, "F") : "No session",   // while Auto-fix waits: when the fix session starts
      watch: mineSay.watchMoves(pr), none: ownerUi.noSession(pr) && !ownerUi.yours(pr)};   // in Your call the call is yours, not "No session"
    const line = (pr.live || []).find(l => l.fix);
    Object.assign(c, {live: line && line.who ? mineSay.short(line.who, pr.repo) : "", liveId: line && line.who,
      solver: pr.solve ? mineSay.short(pr.solve.who, pr.repo) : "", solverId: pr.solve && pr.solve.who});
    const found = new Map();
    for (const i of mineItems.open(pr).filter(i => !i.soft)) {
      const o = owners[i.id] || null, g = GROUPS.find(([holds]) => holds(i, o, c))[1](i, o, c);
      if (!found.has(g.key)) found.set(g.key, Object.assign(g, {items: []}));
      found.get(g.key).items.push(Object.assign({}, i, {owner: o}));
    }
    const shown = [...found.values()].map(g => {
      const h = head(g, t, view);
      g.live = g.key === `s:${c.live}` ? liveWords(line, view) : "";
      return Object.assign(g, h, {items: g.items.map(i => Object.assign(i, {clock: clocked(i, h.clock, view)}))});
    });
    const rank = g => [RANK[g.tone] ?? 3, g.key === "you" ? 0 : 1];
    return shown.sort((a, b) => rank(a)[0] - rank(b)[0] || rank(a)[1] - rank(b)[1]);
  }
  const notRequired = pr => mineItems.open(pr).filter(i => i.soft);   // failing checks nobody needs: not yours, plain rows of their own
  const told = (pr, view) => groups(pr, view).some(g => g.told);   // the session told has a group: its facts are there

  return {groups, notRequired, told};
})();
