// ---------- My PRs' switches: Auto-rebase and Auto review, next to My PRs' title and as rows of the menu-bar panel ----------
// One row per switch: its id (its "?" words, bin/switchhelp.py), its name in the title, the ids of the title's label
// and box, the state's key that holds its {on} (/api/status; none there: its default) and the action that flips it
// (<action>-on|-off, dashboard/server.py). title() draws the title's switches; bind() shows every box of a switch on
// the page (data-switch="<action>": the title's and the panel's rows, ui/shell/) as the state says and flips it: shown
// at once, the answer carries the state. The page's state and act.
const mineSwitches = (() => {
  const SWITCHES = [
    {id: "auto_rebase", name: "Auto-rebase", label: "rebaseSw", box: "autoRebase", key: "autoRebase", action: "auto-rebase", byDefault: false},
    {id: "mine_review", name: "Auto review", label: "mineReviewSw", box: "mineReview", key: "mineReview", action: "mine-review", byDefault: true},
  ];
  const on = s => !!((state[s.key] || {}).on ?? s.byDefault);

  const title = () => SWITCHES.map(s => `<label class="switch small" id="${s.label}"><input type="checkbox" id="${s.box}"`
    + ` data-switch="${s.action}" aria-label="${s.name}"${on(s) ? " checked" : ""}><span class="track"></span>`
    + `<span>${s.name}${switchHelp.circle(s.id)}</span></label>`).join("");

  function bind() {
    document.querySelectorAll("[data-switch]").forEach(box => {
      const s = SWITCHES.find(row => row.action === box.dataset.switch);
      box.checked = on(s);
      box.onchange = () => { const now = box.checked;
        act(`${s.action}-${now ? "on" : "off"}`, box.closest(".switch"), {}, () => state[s.key] = Object.assign({}, state[s.key], {on: now})); };
    });
  }

  return {title, bind};
})();
