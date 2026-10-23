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
// gallery's states are in ui/statemap/mapstates.js. A view gives {when} (the page's own, ownerUi.view()).
const mapRows = (() => {
  const ROUNDS = ["In review", "Reviewing now"];        // the states that come round: "3 rounds"
  const times = row => row.count > 1 ? `${row.count} ${ROUNDS.includes(row.state) ? "rounds" : "times"}` : "";
  const rounds = (row, view) => (row.rounds || []).map(one => [view.when(one.at), one.kind, one.outcome].filter(Boolean).join(" · "));   // a review map's Reviewing now, one line a round
  const words = row => [times(row), row.why].filter(Boolean).join(" · ");
  const CARD = {Review: ["In review"], Fix: ["Fixing"], Push: ["Staged", "Pushing"]};   // the PR states a done step of the card stands for
  const when = (row, view) => row.notRecorded ? "not recorded" : row.card ? "" : view.when(row.last);
  const detail = (row, view) => row.notRecorded ? "PR Watch did not keep this stage" : row.card ? mapLit.FROM_CARD : [view.when(row.last), row.by, row.why].filter(Boolean).join(" · ");
  const joined = (before, row) => before && before.kind === "app" && row.kind === "app" && !!before.card === !!row.card;
  function done(list, view) {                           // the rows in order, two app states in a row as one
    const out = [];
    for (const row of list) {
      const last = out[out.length - 1];
      if (joined(last, row)) Object.assign(last, {label: `${last.label}, ${row.label}`, ids: [...last.ids, mapLit.id(row.table, row.state)], words: words(row), time: when(row, view), detail: detail(row, view)});
      else out.push({kind: row.kind, card: !!row.card, label: row.label, ids: [mapLit.id(row.table, row.state)], words: words(row), time: when(row, view), detail: detail(row, view), rounds: rounds(row, view)});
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
  const kept = (map, view) => !(map.partial && map.keptFrom) ? ""
    : map.ticket ? `Kept from ${view.when(map.keptFrom)}: earlier stages were not recorded`
    : `Kept from ${new Date(map.keptFrom).toLocaleDateString("en-US", {month: "short", day: "numeric"})}`;
  function rows(map, pr, view = ownerUi.view()) {
    const list = done(map.done, view), since = map.now && map.now.since ? view.when(map.now.since) : "";
    const now = map.now && {label: map.now.label, running: map.now.running, words: open(pr, map.now), since,
      detail: [since && `since ${since}`, map.now.words].filter(Boolean).join(" · "), key: "now", ids: [mapLit.id(map.now.part, map.now.state)]};
    return {done: list, now, toGo: map.toGo, kept: kept(map, view),
      line: {done: list.length, now: now && now.label, words: now ? now.words : "", toGo: map.toGo.length}};
  }

  return {rows, withCard};
})();
