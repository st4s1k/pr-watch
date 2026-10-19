// ---------- Settings › Usage: your plan's numbers and PR Watch's share by kind (bin/planusage/) ----------
// FIELDS: the switch "Read my plan's usage from Anthropic" (off on a new install; its help says what is read before
// anything is); mount(form): over the switch, from GET /api/usage, PR Watch's share and the plan's numbers, a row per
// kind of session (passes, model, share) and the way to the model per review. With the read off it shows only what
// PR Watch used this week on this Mac, in two lines. esc: common.js.
const usageTab = (() => {
  const FIELDS = [
    ["usage.read", "Read my plan's usage from Anthropic", "checkbox", "With your Claude Code login on this Mac, the numbers /usage shows; read only, nothing sent anywhere else, only the numbers kept here.", "usage"],
  ];

  function html({read, lines, kinds, failed, spend}) {
    const said = failed ? `<div class="big warn">${esc(failed)}</div>` : "", lead = read ? "big" : "big off";
    return `<div class="ufig">${said}${(lines || []).map((line, at) => `<div class="${at || failed ? "small" : lead}">${esc(line)}</div>`).join("")}</div>`
      + ((kinds || []).length ? `<div class="ufig"><table class="ukinds">${kinds.map(row => `<tr><td>${esc(row.label)}</td>`
        + `<td class="m">${esc(row.facts)}</td><td class="r">${esc(row.share)}</td></tr>`).join("")}</table>`
        + `<div class="small">${esc(spend)} · <a class="linkbtn" href="#settings/auto_review.models.full.model">Model per review ›</a></div></div>` : "");
  }

  const rows = [{label: "Full review of others' PRs", facts: "14 passes · Opus", share: "4 %"},
    {label: "Your first private review", facts: "9 passes · Opus", share: "1.2 %"},
    {label: "Auto-fix and tickets", facts: "3 passes · Opus", share: "0.5 %"}];
  const spend = "Spend less: Sonnet costs about 0.6 of Opus";
  const spec = part("usagetab", {draw: (el, props) => { el.classList.add("usetab"); el.innerHTML = html(props); }, frame: "panel usetab-frame", states: {
    "read on": {read: true, spend, kinds: rows, lines: ["PR Watch: about 6 % of your week on this Mac, 2 % of the window",
      "Your whole week: 37 % used · resets Mon 07:59 · 5 h window 52 % · read 01:20"]},
    "new install": {read: false, spend, kinds: [],
      lines: ["PR Watch this week on this Mac: 32 passes · 2.1 M units", "Turn on the read to see your plan and this in %."]},
    "can't read": {read: true, spend, kinds: rows.map(row => ({...row, share: ""})), failed: "Can't read your plan since 14:20: HTTP 401", lines: []},
  }});

  async function mount(form) {                          // each time Settings draws its form
    const section = form.querySelector("#sec_usage"), box = document.createElement("div");
    box.className = "usetab";
    section.querySelector(".secsub").after(box);
    const answer = await api.get("/api/usage");
    if (box.isConnected && answer.ok) spec.draw(box, answer);
  }
  return {FIELDS, mount};
})();
