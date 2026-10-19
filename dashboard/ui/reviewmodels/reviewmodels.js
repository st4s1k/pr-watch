// ---------- Settings → Reviews, "Model per review": a row per kind of session, its model and its effort ----------
// The rows are the rules GET /api/config sends (bin/reviews/models.py rules(): auto_review.models.<kind>.model
// carries the row's label and the lines of its choices: the open list shows "Opus · Opus 5.5 · Best for everyday,
// complex tasks", the box the name), so the page keeps no list of its own. Each
// list is a field as any other (data-key, its red line), so Save, the checks as you type and the red mark work
// unchanged, on the list at fault only; a value written by hand that is no choice shows, red. The effort's Default
// says the effort the row's model gets (Claude Code keeps one per model: the rule's byModel), and follows the model
// list. esc: common.js.
const reviewModels = (() => {
  const PREFIX = "auto_review.models.";
  const id = key => "f_" + key.replace(/\./g, "_");

  // the choices (ui/dropdown/); one written by hand: shown, the check makes it red
  const listed = (choices, value) => value && !choices.some(([v]) => v === value) ? [...choices, [value, value]] : choices;
  // the effort's choices while the row is on model (byModel: {model: choices}); a model written by hand: the rule's own
  const efforts = (byModel, model) => (byModel || {})[model];

  // each choice with its line, where the rule has one (lines: {value: "Opus 5.5 · Best for everyday, complex tasks"})
  const lined = (choices, lines) => dropdown.pairs(choices).map(c => lines[c.value] ? {...c, line: lines[c.value]} : c);

  function boxField(key, choices, value, label, more = "", lines = {}) {
    return `<div class="field mpart"><span class="name" hidden>${esc(label)}</span>`
      + dropdown.box(lined(listed(choices, value), lines), value, `id="${id(key)}" data-key="${esc(key)}" aria-label="${esc(label)}" aria-describedby="e_${id(key)}"${more}`)
      + `<div class="err" id="e_${id(key)}" hidden></div></div>`;
  }

  function row(kind, rules, value) {
    const model = PREFIX + kind + ".model", effort = PREFIX + kind + ".effort", rule = rules[model];
    const {byModel, choices} = rules[effort], follows = byModel ? ` data-by-model="${esc(JSON.stringify(byModel))}"` : "";
    return `<div class="mrow" data-kind="${esc(kind)}"><label class="name" for="${id(model)}">${esc(rule.label)}</label>`
      + `<div class="mpick">${boxField(model, rule.choices, value(model), `${rule.label} · model`, "", rule.lines)}`
      + `${boxField(effort, efforts(byModel, value(model)) || choices, value(effort), `${rule.label} · effort`, follows)}</div></div>`;
  }

  // rules: setup.RULES as sent; value(key): the value in force (the page's inForce); help: the page's helpHtml
  function field({rules, value, help}) {
    const kinds = Object.keys(rules).filter(key => key.startsWith(PREFIX) && key.endsWith(".model")).map(key => key.split(".")[2]);
    if (!kinds.length) return "";
    return `<div class="field models" id="modelField"><span class="name">Model per review</span>`
      + `<div class="help">${help("Which Claude model and effort each kind of session runs with. Default: what Claude Code uses when you open it. Opus for everyday, complex work; Fable for the hardest, longest tasks; Sonnet and Haiku use less of your plan. Lower effort: faster and uses less; higher: finds more and uses more. A recheck that self-start turns into a full review (most of the PR changed) keeps the recheck's model. Each session's model shows on its card and in Sessions; Activity has the numbers of the week per kind and model.")}</div>`
      + `<div class="mhead" aria-hidden="true"><span>Model</span><span>Effort</span></div>`
      + kinds.map(kind => row(kind, rules, value)).join("") + "</div>";
  }

  function wire(root) {                                 // the effort's Default follows the model
    root.querySelectorAll(".mrow [data-by-model]").forEach(pick => {
      const model = pick.closest(".mrow").querySelector('[data-key$=".model"]');
      model.addEventListener("change", () => {
        const choices = efforts(JSON.parse(pick.dataset.byModel), model.value);
        if (choices) dropdown.setChoices(pick, dropdown.pairs(listed(choices, pick.value)));
      });
    });
  }

  const EFFORTS = said => [["default", `Default (${said})`], ["low", "Low"], ["high", "High"], ["xhigh", "Extra high"]];
  const BY_MODEL = {opus: EFFORTS("Extra high"), fable: EFFORTS("High"), sonnet: EFFORTS("High"), haiku: EFFORTS("High"), default: EFFORTS("Extra high")};
  const MODELS = [["default", "Default (recommended)"], ["opus", "Opus"], ["fable", "Fable"], ["sonnet", "Sonnet"], ["haiku", "Haiku"]];
  const LINES = {default: "Opus 5.5 · Best for everyday, complex tasks", opus: "Opus 5.5 · Best for everyday, complex tasks",
    fable: "Fable 5.1 · Most capable for your hardest and longest-running tasks", sonnet: "Sonnet 5.5 · Efficient for routine tasks",
    haiku: "Haiku 5.5 · Fastest for quick answers"};
  const RULES = {                                       // the gallery's: two kinds
    "auto_review.models.full.model": {choices: MODELS, lines: LINES, label: "Full review of others' PRs"},
    "auto_review.models.full.effort": {choices: BY_MODEL.default, byModel: BY_MODEL},
    "auto_review.models.mine_recheck.model": {choices: MODELS, lines: LINES, label: "Your private recheck"},
    "auto_review.models.mine_recheck.effort": {choices: BY_MODEL.default, byModel: BY_MODEL},
  };
  const IN_FORCE = {"auto_review.models.full.model": "default", "auto_review.models.full.effort": "default",
    "auto_review.models.mine_recheck.model": "default", "auto_review.models.mine_recheck.effort": "default"};
  const draw = (el, {values}) => { el.innerHTML = field({rules: RULES, value: key => values[key], help: text => esc(text)}); };
  return Object.assign(part("reviewmodels", {draw, frame: "panel models-frame", states: {
    "the defaults": {values: IN_FORCE},
    "Fable chosen, a hand-written value": {values: Object.assign({}, IN_FORCE, {"auto_review.models.mine_recheck.model": "fable", "auto_review.models.full.effort": "extreme"})},
  }}), {field, wire});
})();
