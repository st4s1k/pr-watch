// ---------- CI on My PRs: the required checks that still run (bin/cardread.py's runningChecks) ----------
// The maintainer (2026-10-08), on #89: "all looks green and auto merge is on, but not merged": its required test ran
// and the card said nothing. While one runs on a PR with nothing else open (no failed check, no call), the row's
// words say which, "Waits for test" (two or more: "Waits for 2 checks"), with a blue mark: something moves, nobody
// acts. Under them since when, then "then Merge merges it" when that is all Merge waits for (its line's kind
// "checks", bin/automerge/rules.py), else "approved" when approved. Opened: one line per such check, its start,
// "required", the checks passed, and Details on GitHub. One GitHub does not require changes nothing. Mockup:
// mockups/ci-running. The page's esc and needsYouUi; when is a prop.
const ciRunning = (() => {
  const runs = pr => ((pr.ci || {}).runningChecks || []).filter(c => c.required);   // the oldest first
  const names = pr => runs(pr).map(c => c.name);
  const listed = list => list.length < 2 ? list.join("") : `${list.slice(0, -1).join(", ")} and ${list[list.length - 1]}`;
  const merges = pr => (pr.merge || {}).kind === "checks";   // Merge on, and these checks are all it waits for

  function over(pr, s) {                                // s: the card's state, last; a calm one waits for its checks, blue
    const list = names(pr), failed = ((pr.ci || {}).failing || []).length;
    if (!list.length || s.kind !== "clean" || s.needs || failed || needsYouUi.count(pr)) return s;
    return Object.assign({}, s, {kind: "checks", colour: "blue", mark: "chk",
      word: esc(list.length === 1 ? `Waits for ${list[0]}` : `Waits for ${list.length} checks`)});
  }
  function waits(pr, when) {                            // plain text: the row's line under its words
    const list = names(pr), since = list.length && runs(pr)[0].since;
    if (!list.length) return "";
    const after = merges(pr) ? " · then Merge merges it" : pr.reviewDecision === "APPROVED" ? " · approved" : "";
    return `${list.length > 1 ? `${list.join(", ")} ` : ""}running${since ? ` since ${when(since)}` : ""}${after}`;
  }
  function sentence(pr) {                               // plain text, its checks' part of the opened row's sentence
    const list = names(pr), one = list.length === 1;
    if (!list.length) return "";
    return merges(pr) ? `Merge merges it when ${listed(list)} ${one ? "passes" : "pass"}.`
      : `The ${one ? "check" : "checks"} ${listed(list)} still ${one ? "runs" : "run"}.`;
  }
  function lines(pr, when) {                            // the opened row's lines, one per check
    const passed = (pr.ci || {}).passed || 0;
    const more = passed ? ` · ${passed} other ${passed === 1 ? "check" : "checks"} passed` : "";
    return runs(pr).map(c => `<div class="cirun"><span class="nm">${esc(c.name)}</span>`
      + `<span class="run">running${c.since ? ` since ${esc(when(c.since))}` : ""}</span><span class="m">· required${more}</span>`
      + (c.url ? `<a class="det" href="${esc(c.url)}" target="_blank" rel="noopener" title="${esc(c.name)}: its Details on GitHub">Details on GitHub</a>` : "")
      + "</div>").join("");
  }

  function draw(el, {pr, when}) {
    el.innerHTML = `<div class="card"><div>${esc(sentence(pr))}</div><div>${esc(waits(pr, when))}</div>${lines(pr, when)}</div>`;
  }
  const check = (name, required = true) => ({name, required, since: "2026-10-08T17:24:00Z",
    url: `https://github.com/acme/api/actions/runs/1/job/${name.length}`});
  const of = (merge, ...checks) => ({pr: {repo: "api", number: 89, reviewDecision: "APPROVED", merge,
    ci: {state: "running", running: checks.length, passed: 8, runningChecks: checks}}, when: () => "17:24"});
  return Object.assign(part("cirunning", {draw, frame: "panel cirun-frame", states: {
    "Merge on, one check": of({kind: "checks", text: "waits for test (running since 17:24)"}, check("test")),
    "Merge off, approved": of(null, check("test")),
    "two checks": of({kind: "checks", text: "waits for test, polaris (running since 17:24)"}, check("test"), check("polaris")),
    "a long name": of(null, check("integration-tests-against-the-staging-database-with-seed-data")),
  }}), {over, waits, sentence, lines});
})();
