// ---------- The Merged list: merged PRs, one line each; others' at the end of All, yours at the end of My PRs ----------
// Two lists, each with its key ("all": state.merged.prs, "mine": state.merged.mine) on its band and its buttons:
// each list's Clear all, Delete merged branches… and fold act only on its own lines.
// "Merged today N" by the merge icon in violet, newest first: the title opening it on GitHub, then "web #75 · sam ·
// 14:41" (the repo bold; who merged it: "you" for you). What merged before today folds under "N more from yesterday".
// Hovering a line shows Delete branch and × (ui/merged/'s acts). The heading: Clear all takes the whole list off this
// page (nothing on GitHub); on the Mac, Delete merged branches… asks first in one dialog that lists each branch it
// deletes and each it keeps and why, then deletes them. The page's esc, ask, toast, load, when and renderPrs.
const mergedList = (() => {
  const ICON = '<svg class="micon" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">'
    + '<circle cx="4.5" cy="3.5" r="1.8"/><circle cx="4.5" cy="12.5" r="1.8"/><circle cx="11.5" cy="8" r="1.8"/>'
    + '<path d="M4.5 5.3v5.4M4.5 5.3c0 2.2 2.4 2.7 5.2 2.7"/></svg>';
  const KEPT = {used: "an open PR is on it", fork: "it lives in a fork"};   // a branch Delete merged branches… leaves
  const lists = {};                                     // by key: {drawn, olderOpen, deletingAll}
  const of = key => lists[key] || (lists[key] = {
    drawn: [],                                          // the lines on the page: what Clear all and Delete … act on
    olderOpen: false,                                   // "2 more from yesterday", as you left it
    deletingAll: false});                               // Delete merged branches… sent, the answer not in yet
  const listKey = props => props.key || "all";          // "all" or "mine"

  const dayStart = (at, back = 0) => { const d = new Date(at); d.setHours(0, 0, 0, 0); d.setDate(d.getDate() - back); return d.getTime(); };
  const who = pr => pr.byYou ? "you" : pr.mergedBy;
  const ask1 = pr => ({repo: pr.repo, pr: pr.number});

  function line(pr, {when, local}) {                    // title · "web #75 · sam · 14:41" · Delete branch · ×
    const meta = [`#${pr.number}`, who(pr), when(pr.mergedAt)].filter(Boolean).join(" · ");
    return `<div class="mrow merged" id="merged-${esc(pr.repo)}-${pr.number}">${mergedUi.title(pr)}`
      + `<span class="mmeta"${pr.mergedBy ? ` title="merged by ${esc(pr.mergedBy)}"` : ""}><b class="mrepo">${esc(pr.repo)}</b> ${esc(meta)}</span>`
      + `${pr.branchState === "deleted" ? '<span class="mgone">branch deleted</span>' : ""}`
      + `${mergedUi.acts(pr, local)}${mergedUi.refused(pr)}</div>`;
  }
  function plan(list) {                                 // {deletes: [PR], kept: [[PR, why]]}: one PR for each branch
    const seen = new Set(), deletes = [], kept = [];
    for (const pr of list) {
      const branch = pr.fork ? `${pr.repo}#${pr.number}` : `${pr.repo}:${pr.branch}`;   // a fork's: another repo's
      if (seen.has(branch) || !(pr.branchState === "there" || KEPT[pr.branchState])) continue;
      seen.add(branch);
      if (pr.branchState === "there") deletes.push(pr); else kept.push([pr, KEPT[pr.branchState]]);
    }
    return {deletes, kept};
  }
  function heading(list, today, local, key) {
    const bulk = !local || !plan(list).deletes.length ? "" : of(key).deletingAll ? '<button class="linkbtn mbulk" disabled>Deleting…</button>'
      : `<button class="linkbtn mbulk" data-mergedbranches="${key}" title="Deletes their branches on GitHub, after it asks which">Delete merged branches…</button>`;
    return `<div class="mhead"><h2>${ICON}${today ? "Merged today" : "Merged"} <span class="n">${list.length}</span></h2>`
      + `<span class="mheadacts">${bulk}<button class="linkbtn mclear" data-mergedclear="${key}"`
      + ` title="Takes them all off this page; nothing changes on GitHub">Clear all</button></span></div>`;
  }
  function html(list, props) {                          // the band, or "" with nothing merged; props: {when, local, now, key}
    if (!list.length) return "";
    const key = listKey(props), since = dayStart(props.now || Date.now()), today = list.filter(pr => new Date(pr.mergedAt) >= since);
    const older = list.filter(pr => !today.includes(pr)), lines = prs => prs.map(pr => line(pr, props)).join("");
    const fromYesterday = older.every(pr => new Date(pr.mergedAt) >= dayStart(since, 1));
    const fold = today.length && older.length ? `<details class="molder"${of(key).olderOpen ? " open" : ""}><summary>${older.length} more `
      + `from ${fromYesterday ? "yesterday" : "before today"}</summary>${lines(older)}</details>` : lines(today.length ? [] : older);
    return `<div class="band mergedlist" data-mergedlist="${key}">${heading(list, today.length, props.local, key)}${lines(today)}${fold}</div>`;
  }
  function onPage(list, props) {                        // the page's list: what its buttons act on
    const one = of(listKey(props));
    one.drawn = list || [];
    return html(one.drawn, props);
  }
  function bind(root) {
    root.querySelectorAll("[data-mergedlist] details.molder").forEach(d => d.ontoggle = () => {
      of(d.closest("[data-mergedlist]").dataset.mergedlist).olderOpen = d.open; });
  }
  const sample = (more = {}) => html([mergedUi.fixture(Object.assign({repo: "payments", number: 120, title: "Retry the payment call",
    mergedBy: "alex-kim", mergedAt: new Date(Date.now() - 3600e3).toISOString()}, more))], {when, local: false});   // the tour's example; byYou: My PRs'

  async function clearAll(button) {                     // off the page at once; back with a toast if the server says no
    const list = of(button.dataset.mergedclear).drawn.slice(), keys = list.map(mergedUi.keyOf);
    if (!list.length) return;
    mergedUi.hide(keys, true); renderPrs();
    const said = await api.post("/api/merged/clear", {prs: list.map(ask1)})
      .catch(() => ({ok: false, message: "Not cleared: the dashboard did not answer"}));
    if (said.ok) return;
    const gone = new Set((said.results || []).filter(one => one.ok).map(one => `${one.repo}#${one.pr}`));
    mergedUi.hide(keys.filter(key => !gone.has(key)), false); renderPrs(); toast(said.message || "Not cleared", true);
  }
  function asked({deletes, kept}) {                     // the dialog's words: each branch it deletes, each it keeps
    const commits = pr => mergedUi.commitsWord(pr) ? ` (${mergedUi.commitsWord(pr)})` : "";
    return `<p class="mbranches">${deletes.map(pr => `<code title="${esc(`${pr.repo} #${pr.number}`)}">${esc(pr.branch)}</code>${esc(commits(pr))}`).join(" · ")}</p>`
      + (kept.length ? `<p class="mkept">Kept: ${kept.map(([pr, why]) => `${esc(pr.branch)}, ${why}`).join("; ")}.</p>` : "");
  }
  async function deleteAll(button) {                    // asks first; Cancel has the focus, Delete N branches is red
    const one = of(button.dataset.mergedbranches), chosen = plan(one.drawn), n = chosen.deletes.length, many = n === 1 ? "branch" : "branches";
    if (!n || one.deletingAll) return;
    const choice = await ask({title: `Delete ${n} merged ${many} on GitHub?`, body: asked(chosen),
      buttons: [{label: "Cancel", value: "cancel"}, {label: `Delete ${n} ${many}`, value: "delete", danger: true}], focus: "cancel"});
    if (choice !== "delete") return;
    const keys = chosen.deletes.map(pr => mergedUi.keyOf(pr));
    one.deletingAll = true; mergedUi.busy(keys, true); renderPrs();
    const said = await api.post("/api/merged/branches", {prs: chosen.deletes.map(ask1)})
      .catch(() => ({ok: false, message: "Not deleted: the dashboard did not answer"}));
    one.deletingAll = false; mergedUi.busy(keys, false);
    toast(said.message || (said.ok ? "Deleted" : "Not deleted"), !said.ok);
    load();
  }
  const buttons = {mergedclear: clearAll, mergedbranches: deleteAll};   // bindButtons' data-<name>

  const pr = mergedUi.fixture, at = mergedUi.at, now = "2026-10-07T16:00:00Z";
  const props = {when: stamp => stamp.slice(11, 16), local: true, now};
  const today = [pr({repo: "web", number: 75, title: "Keep the cart", mergedAt: at("14", "41")}),
    pr({number: 358, title: "Fix the export", byYou: true, mergedBy: "me", mergedAt: at("13", "02")}),
    pr({number: 149, title: "Use the live price", branchState: "used", usedBy: [231], mergedAt: at("11", "20")})];
  const yesterday = [pr({number: 120, title: "Rename a column", mergedAt: "2026-10-06T17:00:00Z"})];
  const yours = more => pr(Object.assign({mine: true, author: "me", byYou: true, mergedBy: "me", branchState: "deleted"}, more));
  function draw(el, {list, phone, mine, hover, deleting}) {   // mine: in My PRs' band, as on the page; deleting: Delete merged branches… sent
    const one = of(mine ? "mine" : "all");
    one.deletingAll = !!deleting;
    const band = html(list, Object.assign({}, props, phone ? {local: false} : {}, mine ? {key: "mine"} : {}));
    one.deletingAll = false;
    el.innerHTML = mine ? `<div class="band mine">${band}</div>` : band;
    el.querySelectorAll("details.molder").forEach(d => { d.open = true; });
    if (hover) showHover(el, ".mrow");
  }
  return Object.assign(part("mergedlist", {kind: "row", note: "Merged PRs, a line each.",
    lacks: {disabled: "None. Its only disabled button is the busy one."},
    draw, frame: "merged-frame", states: {
    normal: {list: today.concat(yesterday)},
    hover: {list: today.concat(yesterday), hover: true},   // the first line shows its Delete branch and ×
    busy: {list: today.concat(yesterday), deleting: true},
    error: {list: [pr({number: 81, title: "Bump the client", refused: "Protected branch (HTTP 422)"})]},
    "only from yesterday": {list: yesterday},
    "deleted, refused, a fork's": {list: [pr({number: 80, title: "Drop the cache", branchState: "deleted"}),
      pr({number: 81, title: "Bump the client", refused: "Protected branch (HTTP 422)"}),
      pr({number: 82, title: "Fix a typo", fork: true, branchState: "fork"})]},
    "on the phone": {list: today, phone: true},
    "yours, in My PRs": {mine: true, list: [yours({number: 89, title: "Fix the login", mergedAt: at("15", "39")}),
      yours({number: 90, title: "Add dark mode", mergedAt: at("15", "15")}),
      yours({number: 74, title: "Rename a page", mergedAt: "2026-10-06T10:29:00Z"})]},
  }}), {onPage, html, bind, buttons, sample});
})();
