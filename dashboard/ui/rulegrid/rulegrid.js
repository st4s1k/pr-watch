// ---------- Settings → Rules, Effective settings: what each PR gets, repos down and authors across (each group with
// rules, a login named in a rule or in two such groups, anyone else), as the check of the rules as edited answers it
// (POST /api/rules/check: bin/rulemodel.py). Hovering or focusing a cell names the rule that decided and why it won.
// The approval is said once in the key when it is the same in every Full review cell, else in each. esc: common.js ----------
const ruleGrid = (() => {
  const LOOK = {full: "full", comments: "com", none: "off"};

  function cellHtml(cell, approve) {
    const look = cell.level !== "none" && !cell.auto ? "off" : LOOK[cell.level];
    const text = cell.text + (cell.level === "full" && cell.auto && !approve ? ` · ${cell.approve ? "auto" : "manual"} approve` : "");
    return `<td class="c ${look}" tabindex="0" data-tip="${esc(JSON.stringify([cell.text, cell.where, cell.decided, cell.over || ""]))}">${esc(text)}</td>`;
  }

  // grid: {repos, columns: [{name, count, members}], cells: [[cell]], approve: "auto" | "manual" | null}
  function html(grid) {
    const title = `<div class="g-head"><span class="rr-title">Effective settings</span><span class="g-sub">the result of the rules above, for every repo and author</span></div>`;
    if (!grid || !grid.repos.length) return title;      // until the check answers, or with no repo watched
    const head = grid.columns.map(c => `<th${c.members.length > 1 ? ` title="${esc(c.members.join(", "))}"` : ""}>${esc(c.name)}`
      + `${c.count ? ` <i>${c.count}</i>` : ""}</th>`).join("");
    const rows = grid.repos.map((repo, i) => `<tr><th>${esc(repo)}</th>${grid.cells[i].map(cell => cellHtml(cell, grid.approve)).join("")}</tr>`).join("");
    const used = new Set(grid.cells.flat().map(cell => cell.text));
    const keys = [["full", "Full review"], ["com", "Comments only"], ["off", "Not reviewed"], ["off", "Review now only"], ["off", "Notify only"]]
      .filter(([, text], at) => at < 3 || used.has(text))   // the switches' two: only where a cell says them
      .map(([look, text]) => `<span class="k ${look}">${text}</span>`).join("");
    return title + `<div class="g-wrap"><table class="eg"><tr><th></th>${head}</tr>${rows}</table></div>`
      + `<div class="g-key">${keys}${grid.approve ? `<span class="k2">approval: ${grid.approve} everywhere</span>` : ""}</div>`;
  }

  // the deciding rule under the cell, and the one it won over; on the grid's box, not in the table's (it may scroll)
  function tip(root, cell) {
    const [what, where, decided, over] = JSON.parse(cell.dataset.tip);
    const box = Object.assign(document.createElement("div"), {className: "tip", role: "tooltip", id: "ruleGridTip"});
    box.innerHTML = `<b>${esc(what)}</b> ${esc(where)}<br>${esc(decided)}${over ? `<br><span>${esc(over)}</span>` : ""}`;
    const at = cell.getBoundingClientRect(), base = root.getBoundingClientRect();
    Object.assign(box.style, {left: `${at.left - base.left + 30}px`, top: `${at.top - base.top + 40}px`});
    root.append(box);
    cell.classList.add("hov"); cell.setAttribute("aria-describedby", box.id);
  }
  function untip(root) {
    root.querySelectorAll(".tip").forEach(box => box.remove());
    root.querySelectorAll("td.hov").forEach(cell => { cell.classList.remove("hov"); cell.removeAttribute("aria-describedby"); });
  }

  function draw(el, {grid}) {
    el.innerHTML = html(grid);
    el.classList.add("rgrid");
    if (el.dataset.wired) return;
    el.dataset.wired = "1";
    const show = e => { const cell = e.target.closest && e.target.closest("td.c"); if (!cell || cell.classList.contains("hov")) return; untip(el); tip(el, cell); };
    const hide = e => { if (e.target.closest && e.target.closest("td.c") && !e.target.closest("td.c").contains(e.relatedTarget)) untip(el); };
    el.addEventListener("mouseover", show); el.addEventListener("focusin", show);
    el.addEventListener("mouseout", hide); el.addEventListener("focusout", hide);
  }

  const cell = (level, text, where, decided, over, auto = true) => ({level, approve: false, auto, text, where, decided, over});
  const MOCKUP = {repos: ["api", "auth", "platform"], approve: "manual",
    columns: [{name: "dotnet", count: 4, members: ["ana-lee", "dan-moss", "dora-ivy", "mia-kos"]},
      {name: "mobile", count: 5, members: ["bo-reid", "bea-ross", "cy-lane", "eli-park", "fay-wu"]}, {name: "anyone else", count: null, members: []}],
    cells: ["api", "auth", "platform"].map(repo => [
      cell("comments", "Comments only", `for dotnet in ${repo}`, "decided by: PRs by dotnet get Comments only",
        repo === "platform" ? 'it wins over "In platform, PRs by anyone are Not reviewed": an author\'s rule wins over a repo\'s' : null),
      cell("full", "Full review", `for mobile in ${repo}`, "decided by: Reviews are Full review · approval manual", null),
      repo === "platform" ? cell("none", "Not reviewed", "for anyone else in platform", "decided by: In platform, PRs by anyone are Not reviewed", null)
        : repo === "auth" ? cell("full", "Review now only", "for anyone else in auth", "decided by: In auth, Auto review off",
          'it wins over "Automatic review is on": a repo\'s rule wins over Everyone\'s rule', false)
          : cell("full", "Full review", `for anyone else in ${repo}`, "decided by: Reviews are Full review · approval manual", null)])};
  return Object.assign(part("rulegrid", {draw, frame: "panel", states: {"the mockup's rules": {grid: MOCKUP}}}), {html, draw});
})();
