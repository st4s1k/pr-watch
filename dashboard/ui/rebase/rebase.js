// ---------- Rebase: Auto-rebase and Rebase now on My PRs (bin/rebase/) ----------
// A card behind its base: prw draws its red line, Rebase now (Rebasing… while it runs), why Auto-rebase or Rebase now
// skipped it, when Auto-rebase comes and Solve on a conflict (who is on it since) (crates/features/cards/src/minebehind.rs,
// templates/mine_body.html); the page presses them (press, buttons), reads the branch's state as a prompt (prompt) and draws the
// panel row's Rebase now (nowButton). The heading's and the panel caption's Rebase all behind, the last run's summary (its switch: ui/mineswitches/). RebaseAsk: the question before a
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

  function done(pr) {                                   // a rebase made this head: what it did
    const x = pr.rebase;
    return x && x.state === "rebased" ? `<div class="rebased">${esc(x.text.replace(/^rebased/, "Rebased"))} · ${esc(when(x.at))}${x.detail ? ` · ${esc(x.detail)}` : ""}</div>` : "";
  }
  function conflictFiles(pr) {                          // the rebase's try at this head and this main: an older main's files may differ
    const m = pr.behindMain, x = pr.rebase;
    if (m && m.conflicts && m.main && x && x.why === "conflicts" && String(x.main || "").startsWith(m.main)) return x.files || [];
    return m && m.conflicts && pr.conflict ? pr.conflict.files || [] : [];   // the conflict check's trial merge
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
  return Object.assign(part("rebase", {kind: "other", note: "Auto-rebase and Rebase now on a card.", draw, frame: "panel rbask-frame", states: {
    "one, approvals and a check": {prs: [fact("api#199", {approvals: ["lena", "james"], check: "tests/run.sh", follow: [{key: "api#200", branch: "feature/x-part-2"}]})]},
    "one, nothing else": {prs: [fact("api#199", {behind: 1})]},
    "built on a rebased PR": {prs: [fact("api#200", {branch: "feature/x-part-2", base: "feature/x", main: "472b1ff", behind: 1, builtOn: 199})]},
    "all behind": {prs: [fact("api#199", {approvals: ["lena"]}), fact("orders#147", {branch: "a-very-long-branch-name-for-the-fix-of-the-week", behind: 12, check: "make test"})]},
  }}), {press, nowButton, allButton, summary, done, conflictFiles, prompt, buttons});
})();
