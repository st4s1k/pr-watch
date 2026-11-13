// ---------- Activity's numbers of the week: a line per kind of session and model (bin/activity/modelweek.py) ----------
// Over Activity's list, from its answer's "models": each kind and model that ran in the last 7 days, its passes, new
// findings a pass (your private reviews only), the findings later passes raised on code it had read, and its use, so
// a trial of a cheaper model (Settings → Reviews, "Model per review") can be judged. esc: common.js.
const modelWeek = (() => {
  let folded = false;                                   // you closed it: it stays closed through each read
  const NOTE = "Last 7 days. Findings are counted on your private reviews only. Missed: new findings a later pass "
    + "raised on code this one had read. Use in units, tokens weighed as your plan weighs them (Sonnet 0.6 of Opus): "
    + "the shares are of these sessions' use. Settings › Usage shows them in % of your plan.";

  function facts(line) {
    return [`${line.passes} pass${line.passes === 1 ? "" : "es"}`, line.found != null && `${line.found} new finding${line.found === 1 ? "" : "s"} a pass`,
      line.missed != null && `${line.missed} missed, found later`, line.units != null && `${sessionSheet.units(line.units)} a pass`,
      line.share != null && `${line.share} % of the use`].filter(Boolean).join(" · ");
  }

  function html(lines) {                                // "" before any session kept its model
    if (!(lines || []).length) return "";
    return `<details class="mweek"${folded ? "" : " open"}><summary>Models this week</summary>`
      + lines.map(line => `<div class="mwline"><span class="mwkind">${esc(line.label)} · ${esc(line.model)}</span>`
        + `<span class="mwfacts">${esc(facts(line))}</span></div>`).join("")
      + `<div class="mwnote">${esc(NOTE)}</div></details>`;
  }

  const line = more => Object.assign({kind: "mine_recheck", label: "Your private recheck", model: "Sonnet", passes: 12,
    found: 0.8, missed: 1, units: 420000, share: 18}, more);
  function draw(el, {lines}) {
    el.innerHTML = html(lines);
    const fold = el.querySelector("details");
    if (fold) fold.ontoggle = () => folded = !fold.open;
  }
  return part("modelweek", {kind: "other", note: "Activity's numbers of the week.", draw, frame: "panel mweek-frame", states: {
    "three kinds": {lines: [line({kind: "full", label: "Full review of others' PRs", model: "Opus", passes: 9, found: null, missed: null, units: 2100000, share: 61}),
      line({kind: "mine_first", label: "Your first private review", model: "Opus · high effort", passes: 3, found: 2.3, missed: 0, units: 1500000, share: 21}),
      line()]},
    "no logs yet": {lines: [line({found: null, missed: null, units: null, share: null, passes: 1})]},
    "none yet": {lines: []},
  }});
})();
