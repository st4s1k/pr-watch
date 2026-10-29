// ---------- Settings › Usage: your plan's numbers and PR Watch's share by kind (bin/planusage/) ----------
// FIELDS: the switch "Read my plan's usage from Anthropic" (off on a new install; its help says what is read before
// anything is); mount(form): over the switch, from GET /api/usage, PR Watch's share and the plan's numbers, a row per
// kind of session (passes, model, share) and the way to the model per review. With the read off it shows only what
// PR Watch used this week on this Mac, in two lines. limits(): the grid "PR Watch may use" / "Stop PR Watch when I'm
// at" and the resume row, drawn with the form from the config and greyed while the read is off. esc: common.js,
// dropdown: ui/dropdown/; the chart under the head is ui/usagechart/ (it loads the first time it shows: pages.py LATER).
const usageTab = (() => {
  const FIELDS = [
    ["usage.read", "Read my plan's usage from Anthropic", "checkbox", "With your Claude Code login on this Mac, the numbers /usage shows; read only, nothing sent anywhere else, only the numbers kept here.", "usage"],
  ];

  const percents = (none, values) => [["", none], ...values.map(n => [String(n), `${n} %`])];
  const SHARES = percents("No limit", [5, 10, 20, 30, 50]), STOPS = percents("Off", [70, 80, 90]);
  const GRID = [["PR Watch may use", [["usage.window", SHARES], ["usage.week", SHARES]]],
    ["Stop PR Watch when I'm at", [["usage.stop_window", STOPS], ["usage.stop_week", STOPS]]]];
  const HELP = `"May use" is PR Watch's own share; the week's is spread over the week, one day ahead. "Stop" counts everything: your sessions, the web, the phone. A pass starts only if it fits under each, counting the ones already running.`;
  const RESUME = "On: passes stop at the budget line and go on once PR Watch's use is under the resume line, the gap below it. Off: a pass starts only if it fits under the line.";
  const KEYS = ["usage.window", "usage.week", "usage.stop_window", "usage.stop_week", "usage.resume", "usage.gap"];
  const id = key => "f_" + key.replace(/\./g, "_");

  function limits({value}) {                            // value(key): the config's
    const box = ([key, list]) => {
      const now = String(value(key) ?? ""), choices = list.some(([v]) => v === now) ? list : [...list, [now, `${now} %`]];
      return dropdown.box(dropdown.pairs(choices), now, `id="${id(key)}" data-key="${key}" aria-label="${esc(key)}"`);
    };
    const rows = GRID.map(([name, pair]) => `<span class="n">${name}</span>${pair.map(box).join("")}`).join("");
    const gap = value("usage.gap");
    return `<div class="field ulimits"><div class="ugrid"><span></span><span class="h">5-hour window</span><span class="h">Week</span>${rows}</div>`
      + `<div class="uresume" title="${esc(RESUME)}">resume <b id="uresumeAt">—</b> · gap <label class="switch small"><input type="checkbox" id="${id("usage.resume")}" data-key="usage.resume" ${value("usage.resume") ? "checked" : ""}><span class="track"></span></label>`
      + `<input type="number" class="ugap" id="${id("usage.gap")}" data-key="usage.gap" min="0.1" max="50" step="0.1" value="${gap ?? ""}" aria-label="Gap under the budget line, in %"> %</div>`
      + KEYS.map(key => `<div class="err" id="e_${id(key)}" hidden></div>`).join("")   // where Settings says a value is wrong
      + `<div class="uhelp">${esc(HELP)}</div></div>`;
  }

  function dim(section) {                               // the read off: the limits grey (kept); the gap greys with its switch off
    const on = section.querySelector("#" + id("usage.read")).checked, resume = section.querySelector("#" + id("usage.resume")).checked;
    section.querySelector(".ulimits").classList.toggle("ugrey", !on);
    section.querySelectorAll(".ulimits [data-key]").forEach(el => { el.disabled = !on; });
    section.querySelector("#" + id("usage.gap")).classList.toggle("ugrey", !resume);
  }

  function firstRead(section) {                         // the read just turned on with no limit set: week 20 %, the stops 90 %
    const unset = ["usage.window", "usage.week", "usage.stop_window", "usage.stop_week"].every(key => !section.querySelector("#" + id(key)).value);
    if (!unset) return;
    [["usage.week", "20"], ["usage.stop_window", "90"], ["usage.stop_week", "90"]].forEach(([key, pick]) => {
      const control = section.querySelector("#" + id(key));
      dropdown.set(control, pick);
      control.dispatchEvent(new Event("input", {bubbles: true}));   // Settings counts it as a change
    });
  }

  function wire(section) {                              // with the form: the switches grey and fill the limits, a budget moves the default gap
    const gap = section.querySelector("#" + id("usage.gap")), week = section.querySelector("#" + id("usage.week"));
    const placed = () => { gap.placeholder = String((JSON.parse(section.dataset.gaps || "{}"))[week.value] ?? ""); };
    section.addEventListener("input", e => { if (e.target === week) placed(); });
    section.addEventListener("change", e => {
      if (e.target.id === id("usage.read") && e.target.checked) firstRead(section);
      dim(section);
    });
    dim(section);
  }

  function fill(section, {limits}) {                    // once the page has its numbers: the default gaps, the resume line now
    section.dataset.gaps = JSON.stringify(limits.gaps || {});
    const week = section.querySelector("#" + id("usage.week"));
    section.querySelector("#" + id("usage.gap")).placeholder = String((limits.gaps || {})[week.value] ?? "");
    if (limits.resumeAt != null) section.querySelector("#uresumeAt").textContent = `${limits.resumeAt} %`;
  }

  function html({read, lines, kinds, failed, spend, head, waits, chart}) {
    const said = failed ? `<div class="big warn">${esc(failed)}</div>` : "", lead = read ? "big" : "big off";
    return `<div class="ufig">${said}${(lines || []).map((line, at) => `<div class="${at || failed ? "small" : lead}">${esc(line)}</div>`).join("")}`
      + (head ? `<div class="small">${esc(head)}</div>` : "") + (waits ? `<div class="small warn">${esc(waits)}</div>` : "") + `</div>` + (chart ? '<div class="uchartwrap"></div>' : "")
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
    wire(section);
    const answer = await api.get("/api/usage");
    if (box.isConnected && answer.ok) {
      spec.draw(box, answer); fill(section, answer);
      if (answer.chart) { await later("usagechart"); usageChart.wire(box.querySelector(".uchartwrap"), answer.chart); }   // ui/usagechart/
    }
  }
  return {FIELDS, limits, mount};
})();
