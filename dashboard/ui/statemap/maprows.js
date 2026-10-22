// ---------- the state map's list: what GET /api/map says, as the rows "Where it is" shows (ui/statemap/) ----------
// rows(map, pr, view): {done, now, toGo, line, kept}. A done row: {label, words, time, detail, key, ids}; the now row: {label,
// running, words, since, detail, key, ids} (ids: the diagram's boxes it stands for, "<part>:<state>"); consecutive done
// states the app moved itself (kind "app", Staged then Pushing) are one row, "Staged, Pushing". Its grey words: how often
// it came round ("3 rounds" for In review, else "3 times"), then what it did. line: what the head says,
// {done, now, words, toGo}: the card's open points when the card has them (mineReady.points, the one source of the
// header and Merge's step), else the move's own words. kept: "Kept from <day>" while the kept history starts after the PR
// opened. withCard(map, pr, view) adds, while the kept history starts after the PR opened, the steps the card shows done
// (mineStrip.stages: Review, Fix, Push; a Fix or Push with "nothing to" is no state reached) that the kept moves do not hold, as Done rows before them (card: true, the card's fact as their words, "from the card, before the
// kept states"): the one function both the list and the diagram read, so the map tells what the card tells. The
// gallery's states (a waiting PR, a fix session at work, three rounds, two PRs, a subtask, no ticket, a history kept from a
// day, one kept from a day with the card done before, nothing kept) are here too. A view gives {when} (the page's own,
// ownerUi.view()).
const mapRows = (() => {
  const times = row => row.count > 1 ? `${row.count} ${row.state === "In review" ? "rounds" : "times"}` : "";
  const words = row => [times(row), row.why].filter(Boolean).join(" · ");
  const CARD = {Review: ["In review"], Fix: ["Fixing"], Push: ["Staged", "Pushing"]};   // the PR states a done step of the card stands for
  const when = (row, view) => row.card ? "" : view.when(row.last);
  const detail = (row, view) => row.card ? mapLit.FROM_CARD : [view.when(row.last), row.by, row.why].filter(Boolean).join(" · ");
  const joined = (before, row) => before && before.kind === "app" && row.kind === "app" && !!before.card === !!row.card;
  function done(list, view) {                           // the rows in order, two app states in a row as one
    const out = [];
    for (const row of list) {
      const last = out[out.length - 1];
      if (joined(last, row)) Object.assign(last, {label: `${last.label}, ${row.label}`, ids: [...last.ids, mapLit.id(row.table, row.state)], words: words(row), time: when(row, view), detail: detail(row, view)});
      else out.push({kind: row.kind, card: !!row.card, label: row.label, ids: [mapLit.id(row.table, row.state)], words: words(row), time: when(row, view), detail: detail(row, view)});
    }
    return out.map((row, i) => Object.assign(row, {key: `${i}-${row.label}`}));
  }
  function withCard(map, pr, view = ownerUi.view()) {   // the map with the card's done steps before its kept ones
    if (!pr || !map || !map.partial) return map;       // a history kept from the opening is the whole truth
    const had = new Set([...map.done.map(row => row.state), map.now && map.now.state, ...map.toGo.map(row => row.state)]);
    const added = mineStrip.stages(pr, view).filter(st => st.state === "done" && CARD[st.name] && (st.name === "Review" || !/^nothing/.test(st.fact)))
      .flatMap(st => CARD[st.name].filter(state => !had.has(state)).map(state => ({table: "pr", state, label: state,
        kind: state === "Staged" || state === "Pushing" ? "app" : "session", last: null, count: 1, by: "", why: st.fact, card: true})));
    if (!added.length) return map;
    const chain = [...added.map(row => row.state), (map.done[0] || map.now).state];
    return Object.assign({}, map, {done: [...added, ...map.done], partial: false,
      taken: [...new Set([...map.taken, ...chain.map((to, i) => `pr:${i ? chain[i - 1] : ""}>${to}`)])]});
  }
  const open = (pr, now) => ((pr && mineReady.points(pr)) || []).map(point => point.short).join(", then ") || now.words || "";
  const kept = map => map.partial && map.keptFrom
    ? `Kept from ${new Date(map.keptFrom).toLocaleDateString("en-US", {month: "short", day: "numeric"})}` : "";
  function rows(map, pr, view = ownerUi.view()) {
    const list = done(map.done, view), since = map.now && map.now.since ? view.when(map.now.since) : "";
    const now = map.now && {label: map.now.label, running: map.now.running, words: open(pr, map.now), since,
      detail: [since && `since ${since}`, map.now.words].filter(Boolean).join(" · "), key: "now", ids: [mapLit.id(map.now.part, map.now.state)]};
    return {done: list, now, toGo: map.toGo, kept: kept(map),
      line: {done: list.length, now: now && now.label, words: now ? now.words : "", toGo: map.toGo.length}};
  }

  const at = (hour, minute) => new Date(Date.UTC(2026, 9, 22, hour, minute)).toISOString();
  const row = (state, h, m, kind = "session", more = {}) => Object.assign({table: "pr", state, label: state, kind, first: at(h, m), last: at(h, m),
    count: 1, by: "check", why: ""}, more);
  const map = more => Object.assign({ok: true, pr: "api#195", ticket: "API-12", story: "API-12", prs: ["api#195"], keptFrom: at(9, 0), partial: false,
    done: [row("In review", 9, 0, "session", {why: "1 finding from the 09:00 review"}), row("Fixing", 9, 5), row("Staged", 9, 20, "app"),
      row("Pushing", 9, 21, "app", {why: "pushed a03f047"})],
    taken: ["pr:>In review", "pr:In review>Fixing", "pr:Fixing>Staged", "pr:Staged>Pushing", "pr:Pushing>Waits for GitHub"],
    now: {part: "pr", state: "Waits for GitHub", label: "Waits for GitHub", since: at(9, 30), words: "checks run, then an approval", running: false},
    toGo: [{part: "pr", state: "Merging", label: "Merging", who: "you"}, {part: "pr", state: "Merged", label: "Merged", who: "GitHub"}]}, more);
  const state = (more, pr = null) => ({map: map(more), pr, view: {when: () => "09:30"}});
  const states = {
    "waits for GitHub": state({}),
    "a fix session runs": state({now: {part: "pr", state: "Fixing", label: "Fixing", since: at(9, 40), words: "2 findings", running: true}}),
    "In review, 3 rounds": state({done: [row("In review", 9, 0, "session", {count: 3, why: "1 finding"}), row("Fixing", 9, 5),
      row("Staged", 9, 20, "app"), row("Pushing", 9, 21, "app")]}),
    "two PRs": state({prs: ["api#195", "web#7"]}),
    "a subtask": state({ticket: "API-13", story: "API-12"}),
    "no ticket": state({ticket: null, story: null, done: [row("In review", 9, 0)]}),
    "history from Oct 22": state({partial: true, done: [row("Fixing", 9, 5)]}),
    "kept from 03:03, card done before": {map: map({done: [], partial: true, keptFrom: at(3, 3), taken: ["pr:>Waits for GitHub"],
      now: {part: "pr", state: "Waits for GitHub", label: "Waits for GitHub", since: at(3, 3), words: "an approval", running: false}}),
      pr: {repo: "api", number: 195, current: true, calls: [], ci: {state: "green"}, thread: null, reviewDecision: null,
        head: "aa8e194c0ffee", review: {reviewedAt: at(1, 24), findings: [{id: "f1", mark: "fixed"}]}}, view: {when: () => "01:24"}},
    "nothing kept": {map: null, pr: null, view: {when: () => ""}},
  };
  return {rows, withCard, states};
})();
