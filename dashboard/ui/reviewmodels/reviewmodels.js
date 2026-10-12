// ---------- Settings → Reviews, "Model per review": a row per kind of session, its model and its effort ----------
// The rows are the rules GET /api/config sends (bin/reviews/models.py rules(): auto_review.models.<kind>.model
// carries the row's label, the trial's says "trial"; "Default (Opus 5.5)" names Claude Code's own), so the page keeps
// no list of its own. Each list is a field as any other (data-key, its red line), so Save, the checks as you type and
// the red mark work unchanged, on the list at fault only; a value written by hand that is no choice shows, red. The
// effort's Default says the effort the row's model gets (Claude Code keeps one per model: the rule's byModel), and
// follows the model list. The trial's row says so under it while on Sonnet, with a link to Activity's week. esc:
// common.js.
const reviewModels = (() => {
  const PREFIX = "auto_review.models.";
  const id = key => "f_" + key.replace(/\./g, "_");
  const TRIAL = "Trial: Sonnet here, where a miss is cheap and the next pass reads that code again.";

  // the choices (ui/dropdown/); one written by hand: shown, the check makes it red
  const listed = (choices, value) => value && !choices.some(([v]) => v === value) ? [...choices, [value, value]] : choices;
  // the effort's choices while the row is on model (byModel: {model: choices}); a model written by hand: the rule's own
  const efforts = (byModel, model) => (byModel || {})[model];

  function boxField(key, choices, value, label, more = "") {
    return `<div class="field mpart"><span class="name" hidden>${esc(label)}</span>`
      + dropdown.box(dropdown.pairs(listed(choices, value)), value, `id="${id(key)}" data-key="${esc(key)}" aria-label="${esc(label)}" aria-describedby="e_${id(key)}"${more}`)
      + `<div class="err" id="e_${id(key)}" hidden></div></div>`;
  }

  function row(kind, rules, value) {
    const model = PREFIX + kind + ".model", effort = PREFIX + kind + ".effort", rule = rules[model];
    const {byModel, choices} = rules[effort], follows = byModel ? ` data-by-model="${esc(JSON.stringify(byModel))}"` : "";
    const trial = rule.trial ? `<div class="help mtrial"${value(model) === "sonnet" ? "" : " hidden"}>${TRIAL} `
      + `<a href="#activity" data-models-week>The week's numbers</a></div>` : "";
    return `<div class="mrow" data-kind="${esc(kind)}"><label class="name" for="${id(model)}">${esc(rule.label)}</label>`
      + `<div class="mpick">${boxField(model, rule.choices, value(model), `${rule.label} · model`)}`
      + `${boxField(effort, efforts(byModel, value(model)) || choices, value(effort), `${rule.label} · effort`, follows)}</div>`
      + `${trial}</div>`;
  }

  // rules: setup.RULES as sent; value(key): the value in force (the page's inForce); help: the page's helpHtml
  function field({rules, value, help}) {
    const kinds = Object.keys(rules).filter(key => key.startsWith(PREFIX) && key.endsWith(".model")).map(key => key.split(".")[2]);
    if (!kinds.length) return "";
    return `<div class="field models" id="modelField"><span class="name">Model per review</span>`
      + `<div class="help">${help("Which Claude model and effort each kind of session runs with. Opus finds more in large or tricky code; Sonnet uses less of your plan. Default: what Claude Code uses when you open it. Lower effort: faster and uses less; higher: finds more and uses more. A recheck that self-start turns into a full review (most of the PR changed) keeps the recheck's model. Each session's model shows on its card and in Sessions; Activity has the numbers of the week per kind and model.")}</div>`
      + `<div class="mhead" aria-hidden="true"><span>Model</span><span>Effort</span></div>`
      + kinds.map(kind => row(kind, rules, value)).join("") + "</div>";
  }

  function wire(root, {week}) {                         // the effort's Default and the trial's line follow the model; its link opens Activity
    root.querySelectorAll(".mrow [data-by-model]").forEach(pick => {
      const model = pick.closest(".mrow").querySelector('[data-key$=".model"]');
      model.addEventListener("change", () => {
        const choices = efforts(JSON.parse(pick.dataset.byModel), model.value);
        if (choices) dropdown.setChoices(pick, dropdown.pairs(listed(choices, pick.value)));
      });
    });
    root.querySelectorAll(".mrow .mtrial").forEach(line => {
      const pick = line.closest(".mrow").querySelector('[data-key$=".model"]');
      pick.addEventListener("change", () => line.hidden = pick.value !== "sonnet");
      line.querySelector("[data-models-week]").onclick = e => { e.preventDefault(); week(); };
    });
  }

  const EFFORTS = said => [["default", `Default (${said})`], ["low", "Low"], ["high", "High"], ["xhigh", "Extra high"]];
  const BY_MODEL = {opus: EFFORTS("Extra high"), sonnet: EFFORTS("High"), default: EFFORTS("Extra high")};
  const RULES = {                                       // the gallery's: two kinds, the trial's on Sonnet
    "auto_review.models.full.model": {choices: [["opus", "Opus"], ["sonnet", "Sonnet"], ["default", "Default (Opus 5.5)"]], label: "Full review of others' PRs"},
    "auto_review.models.full.effort": {choices: BY_MODEL.default, byModel: BY_MODEL},
    "auto_review.models.mine_recheck.model": {choices: [["opus", "Opus"], ["sonnet", "Sonnet"], ["default", "Default (Opus 5.5)"]], label: "Your private recheck", trial: true},
    "auto_review.models.mine_recheck.effort": {choices: BY_MODEL.default, byModel: BY_MODEL},
  };
  const IN_FORCE = {"auto_review.models.full.model": "opus", "auto_review.models.full.effort": "default",
    "auto_review.models.mine_recheck.model": "sonnet", "auto_review.models.mine_recheck.effort": "default"};
  const draw = (el, {values}) => { el.innerHTML = field({rules: RULES, value: key => values[key], help: text => esc(text)}); };
  return Object.assign(part("reviewmodels", {draw, frame: "panel models-frame", states: {
    "the defaults": {values: IN_FORCE},
    "the trial off, a hand-written value": {values: Object.assign({}, IN_FORCE, {"auto_review.models.mine_recheck.model": "opus", "auto_review.models.full.effort": "extreme"})},
  }}), {field, wire});
})();
