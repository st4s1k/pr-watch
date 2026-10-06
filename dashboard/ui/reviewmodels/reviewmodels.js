// ---------- Settings → Reviews, "Model per review": a row per kind of session, its model and its effort ----------
// The rows come from the rules GET /api/config sends (bin/reviewmodels.py rules(): auto_review.models.<kind>.model
// carries the row's label, the trial's says "trial"), so the page keeps no list of its own. Each list of a row is a
// field of the sheet as any other (data-key, its own red line under it), so Save, the checks as you type and the red
// mark work unchanged, on the list at fault only; a value config.json has by hand that is none of the choices shows,
// red. The trial's row (Sonnet by
// default) says so under it while it is on Sonnet, with a link to Activity's numbers of the week. esc: common.js.
const reviewModels = (() => {
  const PREFIX = "auto_review.models.";
  const id = key => "f_" + key.replace(/\./g, "_");
  const TRIAL = "Trial: Sonnet here, where a miss is cheap and the next pass reads that code again.";

  function select(key, rule, value, label) {           // the choices; one written by hand: shown, the check makes it red
    const choices = [...rule.choices];
    if (value && !choices.some(([v]) => v === value)) choices.push([value, value]);
    return `<div class="field mpart"><span class="name" hidden>${esc(label)}</span>`
      + `<select id="${id(key)}" data-key="${esc(key)}" aria-label="${esc(label)}" aria-describedby="e_${id(key)}">`
      + choices.map(([v, name]) => `<option value="${esc(v)}"${v === value ? " selected" : ""}>${esc(name)}</option>`).join("")
      + `</select><div class="err" id="e_${id(key)}" hidden></div></div>`;
  }

  function row(kind, rules, value) {
    const model = PREFIX + kind + ".model", effort = PREFIX + kind + ".effort", rule = rules[model];
    const trial = rule.trial ? `<div class="help mtrial"${value(model) === "sonnet" ? "" : " hidden"}>${TRIAL} `
      + `<a href="#activity" data-models-week>The week's numbers</a></div>` : "";
    return `<div class="mrow" data-kind="${esc(kind)}"><label class="name" for="${id(model)}">${esc(rule.label)}</label>`
      + `<div class="mpick">${select(model, rule, value(model), `${rule.label} · model`)}${select(effort, rules[effort], value(effort), `${rule.label} · effort`)}</div>`
      + `${trial}</div>`;
  }

  // rules: setup.RULES as sent; value(key): the value in force (the page's inForce); help: the page's helpHtml
  function field({rules, value, help}) {
    const kinds = Object.keys(rules).filter(key => key.startsWith(PREFIX) && key.endsWith(".model")).map(key => key.split(".")[2]);
    if (!kinds.length) return "";
    return `<div class="field models" id="modelField"><span class="name">Model per review</span>`
      + `<div class="help">${help("Which Claude model and effort each kind of session runs with. Opus finds more in large or tricky code; Sonnet uses less of your plan. Claude Code's default: what Claude Code uses when you open it. Lower effort: faster and uses less; higher: finds more and uses more. A recheck that self-start turns into a full review (most of the PR changed) keeps the recheck's model. Each session's model shows on its card and in Sessions; Activity has the numbers of the week per kind and model.")}</div>`
      + `<div class="mhead" aria-hidden="true"><span>Model</span><span>Effort</span></div>`
      + kinds.map(kind => row(kind, rules, value)).join("") + "</div>";
  }

  function wire(root, {week}) {                         // the trial's line follows its list; its link opens Activity
    root.querySelectorAll(".mrow .mtrial").forEach(line => {
      const pick = line.closest(".mrow").querySelector('select[data-key$=".model"]');
      pick.addEventListener("change", () => line.hidden = pick.value !== "sonnet");
      line.querySelector("[data-models-week]").onclick = e => { e.preventDefault(); week(); };
    });
  }

  const RULES = {                                       // the gallery's: two kinds, the trial's on Sonnet
    "auto_review.models.full.model": {choices: [["opus", "Opus"], ["sonnet", "Sonnet"], ["default", "Claude Code's default"]], label: "Full review of others' PRs"},
    "auto_review.models.full.effort": {choices: [["default", "Claude Code's default"], ["low", "Low"], ["high", "High"]]},
    "auto_review.models.mine_recheck.model": {choices: [["opus", "Opus"], ["sonnet", "Sonnet"], ["default", "Claude Code's default"]], label: "Your private recheck", trial: true},
    "auto_review.models.mine_recheck.effort": {choices: [["default", "Claude Code's default"], ["low", "Low"], ["high", "High"]]},
  };
  const IN_FORCE = {"auto_review.models.full.model": "opus", "auto_review.models.full.effort": "default",
    "auto_review.models.mine_recheck.model": "sonnet", "auto_review.models.mine_recheck.effort": "default"};
  const draw = (el, {values}) => { el.innerHTML = field({rules: RULES, value: key => values[key], help: text => esc(text)}); };
  return Object.assign(part("reviewmodels", {draw, frame: "panel models-frame", states: {
    "the defaults": {values: IN_FORCE},
    "the trial off, a hand-written value": {values: Object.assign({}, IN_FORCE, {"auto_review.models.mine_recheck.model": "opus", "auto_review.models.full.effort": "extreme"})},
  }}), {field, wire});
})();
