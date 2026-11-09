// ---------- Rebase: Auto-rebase and Rebase now on My PRs (bin/rebase/) ----------
// A card behind its base: its word and red line, Rebase now (Rebasing… while it runs), why Auto-rebase or Rebase now
// skipped it, when Auto-rebase comes, what a rebase did, the branch's state as a prompt, Solve on a conflict (who is on it since). The heading's and the panel
// caption's Rebase all behind, the last run's summary (its switch: ui/mineswitches/). RebaseAsk: the question before a
// push, in the Shut down dialog's technical layout. The page's esc, when, ICON, state, ask, act, toast; staleMain.
const rebaseUi = (() => {
  const {html, render} = htmPreact;
  const short = key => key.replace("#", " #");
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const run = () => (state.autoRebase || {}).running || [];
  const follows = p => (p.follow || []).map(f => short(f.key)).join(", ");   // your PRs built on it: they follow
  const followWords = p => follows(p) && ` · ${follows(p)} follow${p.follow.length === 1 ? "s" : ""}`;

  function RebaseAsk({prs}) {                           // prs: the answer's facts, {key, branch, head, main, behind, approvals, check, follow}
    const [p] = prs;
    if (prs.length === 1) return html`<div class="rbask">
      <span class="k">Pushes</span><span><code>${p.branch}</code> ${p.head} → (new head) with --force-with-lease</span>
      <span class="k">${p.builtOn ? "Base" : "Main"}</span><span>${`${p.main}${p.builtOn ? `, #${p.builtOn} rebased` : ""} (${p.behind} commit${p.behind === 1 ? "" : "s"} ahead of the branch)`}</span>
      <span class="k">Then</span><span>${["CI reruns", p.approvals.length && `approvals by ${p.approvals.join(", ")} may be dismissed`].filter(Boolean).join(" · ")}</span>
      ${p.check && html`<span class="k">Check</span><span><code>${p.check}</code> before the push</span>`}
      ${follows(p) && html`<span class="k">Follows</span><span>${p.follow.map((f, i) => html`${i ? ", " : ""}${short(f.key)} <code>${f.branch}</code>`)}: built on it, moved onto the new head</span>`}
    </div>`;
    return html`<div class="rbask">
      ${prs.map(q => html`<span class="k">${short(q.key)}</span><span><code>${q.branch}</code>${` · behind ${q.behind}`
        + (q.approvals.length ? ` · drops ${q.approvals.join(", ")}` : "") + (q.check ? " · check first" : "")
        + followWords(q)}</span>`)}
      <span class="k">Then</span><span>one after another, each with --force-with-lease · CI reruns on each</span>
    </div>`;
  }

  const draw = (el, props) => render(html`<${RebaseAsk} ...${props}/>`, el);

  // Rebase now (one key) or Rebase all (several): asks first with what it would do, read from GitHub now; a push
  // may drop approvals, so the answer is a red Rebase and the focus stays on Cancel
  async function press(keys, button) {
    if (button) button.disabled = true;
    const asked = await api.post("/api/action", {action: "rebase-now", prs: keys, ask: true})
      .catch(() => ({ok: false, message: "Not rebased: the dashboard did not answer"}));
    if (button) button.disabled = false;
    if (!asked.ok) return toast(asked.message || "Not rebased", true);
    const prs = asked.prs, left = (asked.refused || []).length ? `Left alone: ${asked.refused.join("; ")}` : "";
    const title = prs.length === 1 ? `Rebase ${short(prs[0].key)} on ${prs[0].base}?` : `Rebase ${prs.length} PRs on main?`;
    const buttons = [{label: "Cancel", value: "cancel"}, {label: prs.length === 1 ? "Rebase" : "Rebase all", value: "go", danger: true}];
    let shown;
    if (PANEL) shown = ask({title, buttons, sub: [...prs.map(p => `${short(p.key)} · ${p.branch} · behind ${p.behind}`
      + (p.approvals.length ? ` · drops ${p.approvals.join(", ")}` : "") + followWords(p)), "CI reruns; pushed with --force-with-lease", left].filter(Boolean).map(line => esc(line)).join("<br>")});
    else { shown = ask({title, sub: esc(left), body: '<div id="rbaskBody"></div>', buttons, focus: "cancel"}); draw($("rbaskBody"), {prs}); }
    if (await shown === "go") act("rebase-now", null, {prs: prs.map(p => p.key)});
  }

  const behindMain = pr => pr.behindMain && pr.behindMain.main && !pr.fork;   // on the default branch, not a fork's
  const able = pr => behindMain(pr) || !!(pr.behindMain && pr.follows && !pr.fork);   // or left behind by a rebase of its base PR
  function nowButton(pr, panel) {                       // a card behind main, and its row in the panel
    if (!able(pr)) return "";
    if (run().includes(keyOf(pr))) return `<span class="rbnow">${ICON.spinner}Rebasing…</span>`;
    const busy = pr.background && pr.background.phase === "reviewing";
    return `<button class="${panel ? "" : "linkbtn"}" data-rebasenow="${esc(keyOf(pr))}"${busy ? " disabled" : ""} title="${busy
      ? "Its private review runs now: rebase it once that is done" : `${behindMain(pr) ? "Rebase the branch on main" : `Move its own commits onto #${pr.follows}'s rebased head`} and push it, now (asks first): CI reruns, approvals may drop`}">Rebase now</button>`;
  }
  function allButton(prs) {                             // two or more behind main: all of them, one after another
    const behind = prs.filter(pr => behindMain(pr) && !run().includes(keyOf(pr)));
    return behind.length < 2 ? "" : `<button class="linkbtn rball" data-rebaseall="${esc(behind.map(keyOf).join(" "))}"`
      + ` title="Rebase each of your PRs behind main on it and push them, one after another (asks first)">Rebase all behind (${behind.length})</button>`;
  }
  function summary() {                                  // the last run's line, for an hour
    const s = (state.autoRebase || {}).summary;
    return s && Date.now() - Date.parse(s.at) < 3600e3 ? `<p class="rbsum">Rebase now · ${esc(when(s.at))}: ${esc(s.text)}</p>` : "";
  }

  const autoLifts = pr => pr.state === "behind_main" || (pr.state === "fixing" && !(pr.live || []).some(l => l.fix));   // Auto-rebase works in Behind main and frees a Fixing PR whose session ended; never Your call
  function note(pr) {                                   // on this head: why it was not rebased (red), or that Auto-rebase comes
    const x = pr.rebase, ar = state.autoRebase || {};
    if (x && x.state === "skipped") return `<span class="rbskip">Not rebased: ${esc(x.text.replace(/^not rebased: /, ""))} (${esc(when(x.at))})</span>${x.detail
      ? `<details><summary>details</summary><pre>${esc(x.detail)}</pre></details>` : ""}`;
    if (!ar.on || !able(pr) || run().includes(keyOf(pr)) || !autoLifts(pr)) return "";   // never by itself
    const w = state.watcher || {}, hours = (state.autoReview || {}).hours || {};
    const comes = w.off ? "once you power on" : hours.active === false ? `when the working hours start${hours.from ? ` (${hours.from})` : ""}`
      : Number(w.interval) === 0 ? "at the next Check now" : "at the next check";
    return `<span class="rbnote">Auto-rebase is on: rebased ${esc(comes)}.</span>`;
  }
  function done(pr) {                                   // a rebase made this head: what it did
    const x = pr.rebase;
    return x && x.state === "rebased" ? `<div class="rebased">${esc(x.text.replace(/^rebased/, "Rebased"))} · ${esc(when(x.at))}${x.detail ? ` · ${esc(x.detail)}` : ""}</div>` : "";
  }
  function conflictFiles(pr) {                          // the rebase's try at this head and this main: an older main's files may differ
    const m = pr.behindMain, x = pr.rebase;
    if (m && m.conflicts && m.main && x && x.why === "conflicts" && String(x.main || "").startsWith(m.main)) return x.files || [];
    return m && m.conflicts && pr.conflict ? pr.conflict.files || [] : [];   // the conflict check's trial merge
  }
  const moved = ({behindMain: m, rebase: x}) =>          // the open PR it builds on moved, no conflict, no skip: grey
    !!(m && m.pr && !m.conflicts) && !(x && x.state === "skipped");
  const urgent = pr => !!pr.behindMain && !moved(pr);
  function cardState(pr) {                              // {kind, word, title, colour, rank, needs}: Behind its base, cut to 24
    if (moved(pr)) return {kind: "basemoved", word: "Base moved", colour: "grey", rank: 3};
    const m = pr.behindMain, b = m.branch || "main", cut = b.length > 24 ? b.slice(0, 23) + "…" : b;
    return Object.assign({kind: "behind", colour: "red", rank: 1, needs: true},
      m.conflicts ? {word: "Conflicts"} : {word: esc(`Behind ${cut}`), title: cut === b ? "" : `Behind ${b}`});
  }
  function lacking(m) {                                 // what behind means: "1 commit of feature/x (#72) is not in this branch"
    const of = `${m.branch || "main"}${m.pr ? ` (#${m.pr})` : ""}`;
    return m.behind > 0 ? `${m.behind} commit${m.behind === 1 ? ` of ${of} is` : `s of ${of} are`} not in this branch`
      : `${of} has commits that are not in this branch`;
  }
  function line(pr) {                                   // the red line (grey: Base moved), Copy as prompt; nothing to GitHub
    const m = pr.behindMain, quiet = moved(pr);
    if (!m) return "";
    const b = esc(m.branch || "main"), what = m.conflicts ? `Conflicts with ${b}` : quiet ? "Base moved" : `Behind ${b}`, files = conflictFiles(pr);
    const staleLink = staleMain.link(pr);
    return `<div class="behind${quiet ? " moved" : ""}"><span>${staleLink ? `<a href="${esc(staleLink.url)}" target="_blank" rel="noopener" title="${esc(staleLink.title)}">${what}</a>` : what}${m.conflicts
      ? files.length ? ` in ${esc(files.join(", "))}.` : "." : `${m.main ? ` (${esc(m.main)})` : ""}: ${esc(lacking(m))}.`}</span>`
      + `<button class="linkbtn" data-rebase="${esc(keyOf(pr))}" title="The branch's state as text, to paste into a session open in this repo">Copy as prompt${ICON.robot}</button>${m.conflicts ? solve(pr) : ""}${nowButton(pr)}${note(pr)}</div>${suggested(pr)}`;
  }
  function solve(pr) {                                  // Solve (bin/solveconflict.py), or who has it since
    if (pr.solve) return `<span class="rbsolve">${esc(pr.solve.who)} is on it · ${esc(when(pr.solve.at))}</span>`;
    return `<button class="linkbtn" data-rebasesolve="${esc(keyOf(pr))}" title="A conflict session rebases on main, solves the conflicts and runs the tests; PR Watch pushes with a lease">Solve</button>`;
  }
  function suggested(pr) {                              // the conflict pass's (bin/rebase/), never on GitHub
    const c = pr.conflict;
    if (!c || !c.suggestions) return "";
    return `<div class="csug"><div class="fhead">Suggested resolution · ${esc(when(c.suggestedAt))} · the choice is yours</div><pre>${esc(c.suggestions)}</pre></div>`;
  }
  function prompt(pr) {                                 // the branch's state only: what to do is the session's (and its person's) call
    const m = pr.behindMain, b = m.branch || "main", files = conflictFiles(pr);
    return `Branch behind ${b}${m.main ? `: ${b} is at ${m.main}${m.forked ? `; the branch's base is ${m.forked}` : ""}` : ""}.`
      + (m.conflicts ? `\nConflicts with ${b}${files.length ? ` in: ${files.join(", ")}` : ""}.` : "")
      + (m.conflicts && pr.conflict && pr.conflict.suggestions ? `\n\nSuggested resolution (pr-watch's conflict pass):\n${pr.conflict.suggestions}` : "");
  }

  const buttons = {                                     // bindButtons' data-<name>: what each does
    rebase: b => { const pr = (state.myPrs || []).find(p => keyOf(p) === b.dataset.rebase); if (pr && pr.behindMain) copyText(prompt(pr), "the prompt"); },
    rebasenow: b => press([b.dataset.rebasenow], b),
    rebaseall: b => press(b.dataset.rebaseall.split(" "), b),
    rebasesolve: b => { const [repo, n] = b.dataset.rebasesolve.split("#"); act("conflict-solve", b, {repo, pr: Number(n)}); },
  };
  const fact = (key, more = {}) => Object.assign({key, branch: "feature/x", head: "4f1a2b3", base: "main", main: "302518f", behind: 3, approvals: [], check: "", follow: []}, more);
  return Object.assign(part("rebase", {draw, frame: "panel rbask-frame", states: {
    "one, approvals and a check": {prs: [fact("api#199", {approvals: ["lena", "james"], check: "tests/run.sh", follow: [{key: "api#200", branch: "feature/x-part-2"}]})]},
    "one, nothing else": {prs: [fact("api#199", {behind: 1})]},
    "built on a rebased PR": {prs: [fact("api#200", {branch: "feature/x-part-2", base: "feature/x", main: "472b1ff", behind: 1, builtOn: 199})]},
    "all behind": {prs: [fact("api#199", {approvals: ["lena"]}), fact("orders#147", {branch: "a-very-long-branch-name-for-the-fix-of-the-week", behind: 12, check: "make test"})]},
  }}), {press, urgent, cardState, line, solve, nowButton, allButton, summary, note, done, conflictFiles, prompt, buttons});
})();
