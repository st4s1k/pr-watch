// ---------- My PRs' switches: Auto-rebase by My PRs' title, Review, Fix, Push and Merge in its flow (ui/mineflow/),
// and rows of the menu-bar panel ----------
// One row per switch: its id (its "?" words, bin/switchhelp.py), its name, the ids of its label and box where a test
// or the tour looks for them, the state's key that holds its {on} (/api/status; none there: its default), the action
// that flips it (<action>-on|-off, dashboard/server.py), the switch it needs on (needs: greyed and locked while
// that one is off) and whether it sends to GitHub by itself (writes). title() draws the title's switch; step(action)
// is a switch for the flow; writes() is true while one that writes is on; bind() shows every box
// of a switch on the page (data-switch="<action>": the title's, the flow's and the panel's rows, ui/shell/) as the
// state says and flips it: shown at once, the answer carries the state. The page's state and act.
const mineSwitches = (() => {
  const SWITCHES = [
    {id: "auto_rebase", name: "Auto-rebase", ids: ["rebaseSw", "autoRebase"], key: "autoRebase", action: "auto-rebase", byDefault: false, writes: true},
    {id: "mine_review", name: "Auto review for My PRs", ids: ["mineReviewSw", "mineReview"], key: "mineReview", action: "mine-review", byDefault: true},
    {id: "auto_fix", name: "Enable Auto-fix", key: "autoFix", action: "auto-fix", byDefault: false},
    {id: "auto_push", name: "Enable Auto-push", key: "autoPush", action: "auto-push", byDefault: true, needs: "auto-fix"},
    {id: "auto_merge", name: "Merge", key: "autoMerge", action: "auto-merge", byDefault: false, writes: true},
  ];
  const find = action => SWITCHES.find(row => row.action === action);
  const on = s => !!((state[s.key] || {}).on ?? s.byDefault);
  const locked = s => !!s.needs && !on(find(s.needs));

  const title = () => { const s = find("auto-rebase");
    return `<label class="switch small wordsfirst" id="${s.ids[0]}"><input type="checkbox" id="${s.ids[1]}" data-switch="${s.action}"`
      + ` aria-label="${s.name}"${on(s) ? " checked" : ""}><span class="track"></span>`
      + `<span>${s.name}${switchHelp.circle(s.id)}</span></label>`; };

  const step = action => { const s = find(action);   // {label, help, ids, on, locked, needs: the action it needs on}
    return {label: s.name, help: s.id, ids: s.ids, on: on(s), locked: locked(s), needs: s.needs}; };
  const writes = () => SWITCHES.some(s => s.writes && on(s));

  function bind() {
    document.querySelectorAll("[data-switch]").forEach(box => {
      const s = find(box.dataset.switch);
      box.checked = on(s); box.disabled = locked(s);
      box.onchange = () => { const now = box.checked;
        act(`${s.action}-${now ? "on" : "off"}`, box.closest(".switch"), {}, () => state[s.key] = Object.assign({}, state[s.key], {on: now})); };
    });
  }

  return {title, step, writes, bind};
})();
