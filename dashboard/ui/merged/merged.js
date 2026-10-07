// ---------- Merged PRs: a day on the page, in violet (bin/merged/; state.merged: {prs: others', mine: yours}) ----------
// Others' sit in Quiet, yours in My PRs' last group "Merged", folded. Each says "Merged" and "merged 14:41 by <login>"
// in GitHub's merged purple (--merged), its title opening it on GitHub; no Review now, no queue, no channel.
// × takes it off this page (nothing on GitHub); Delete remote branch, red and only on the Mac, asks first in the Shut
// down dialog's layout and deletes its head branch on GitHub. Not offered for a fork's branch, nor for one an open PR
// is on, based on it or opened from it (GitHub would close that PR: the hover names it). The page's esc, ask, toast, load and renderPrs.
const mergedUi = (() => {
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const removed = new Set();                            // × pressed: gone at once, before the server's answer
  const deleting = new Set();                           // Delete remote branch sent, the answer not in yet
  let groupOpen = false;                                // My PRs' Merged group, as you left it

  const commitsWord = pr => {                           // "2 new commits": pushed on the branch after the merge
    const n = (pr.newCommits || []).length;
    return n ? `${n}${pr.moreCommits ? "+" : ""} new commit${n === 1 && !pr.moreCommits ? "" : "s"}` : "";
  };
  function branchButton(pr, local) {                    // the title line's Delete remote branch, or what stands for it
    if (!local || pr.branchState === "fork" || pr.branchState === "deleted") return "";
    const key = esc(keyOf(pr)), more = commitsWord(pr);
    if (pr.branchState === "used") {
      const one = pr.usedBy.length === 1, prs = pr.usedBy.map(n => `#${n}`).join(", ");
      return `<span class="mused" title="${esc(`${prs} ${one ? "is" : "are"} open on ${pr.branch}: deleting it would close ${one ? "that PR" : "those PRs"} on GitHub.`)}">`
        + `<button class="danger mbranch" disabled>Delete remote branch</button></span>`;
    }
    if (deleting.has(keyOf(pr))) return `<button class="danger mbranch" disabled>Deleting…</button>`;
    return `<button class="danger mbranch" data-mergedbranch="${key}" title="${esc(`Deletes ${pr.branch} on GitHub, after it asks; your local branch and the PR stay`)}">Delete remote branch${more ? ` · ${more}` : ""}</button>`;
  }
  function acts(pr, local) {
    return `<span class="acts">${branchButton(pr, local)}<button class="linkbtn mx" data-mergedremove="${esc(keyOf(pr))}"`
      + ` title="Remove: takes it off this page; nothing changes on GitHub" aria-label="Remove ${esc(keyOf(pr))} from this page">×</button></span>`;
  }
  const word = (pr, when) => `<span class="state violet">Merged</span><span class="mwhen">merged ${esc(when(pr.mergedAt))}`
    + `${pr.mergedBy ? ` by ${esc(pr.mergedBy)}` : ""}</span>`;
  const gone = pr => pr.branchState === "deleted" ? `<div class="mline">branch deleted</div>` : "";   // what became of
  const refused = pr => pr.refused ? `<div class="mline bad">${esc(pr.branch)} not deleted: ${esc(pr.refused)}</div>` : "";   // its branch
  const title = pr => `<a class="title" href="${esc(pr.url)}" target="_blank" rel="noopener" title="${esc(pr.title)}">${esc(pr.title)}</a>`;

  function row(pr, {when, local}) {                     // in Quiet, after the approved and the drafts
    return `<div class="row merged" id="merged-${esc(pr.repo)}-${pr.number}"><span class="tag">${esc(pr.repo)}</span>`
      + `<span class="head">${title(pr)}${byline(pr)}${gone(pr)}</span>`
      + `${word(pr, when)}${acts(pr, local)}${refused(pr)}</div>`;   // a refusal: a line of its own, the whole width
  }
  function card(pr, {when, local}) {                    // in My PRs' Merged group: one line, as a folded card
    return `<div class="card minecard s-violet merged" id="merged-${esc(pr.repo)}-${pr.number}"><div class="top"><span class="tag">${esc(pr.repo)}</span>`
      + `<span class="head">${title(pr)}</span>${word(pr, when)}${acts(pr, local)}</div>${gone(pr)}${refused(pr)}</div>`;
  }
  const shown = (list, tab) => (list || []).filter(pr => !removed.has(keyOf(pr)) && (!tab || tab === "all" || pr.repo === tab));
  function group(prs, props) {                          // My PRs' last group, folded until you open it
    const list = shown(prs);
    return list.length ? `<details class="mgroup"${groupOpen ? " open" : ""}><summary><h2>Merged <span class="n">${list.length}</span>`
      + `<span class="n">· the last ${esc(props.keep)}</span></h2></summary>${list.map(pr => card(pr, props)).join("")}</details>` : "";
  }
  function bind(root) {
    root.querySelectorAll("details.mgroup").forEach(d => d.ontoggle = () => { groupOpen = d.open; });
  }

  const find = key => (state.merged ? state.merged.prs.concat(state.merged.mine) : []).find(pr => keyOf(pr) === key);
  async function remove(button) {                       // ×: off the page at once; back with a toast if the server says no
    const key = button.dataset.mergedremove, pr = find(key);
    if (!pr) return;
    removed.add(key); renderPrs();
    const said = await api.post("/api/merged/remove", {repo: pr.repo, pr: pr.number})
      .catch(() => ({ok: false, message: "Not removed: the dashboard did not answer"}));
    if (!said.ok) { removed.delete(key); renderPrs(); toast(said.message || "Not removed", true); }
  }
  async function deleteBranch(button) {                 // asks first; Cancel has the focus, Delete branch is red
    const key = button.dataset.mergedbranch, pr = find(key);
    if (!pr) return;
    const commits = pr.newCommits || [];
    const body = commits.length ? `<p>Pushed to it after the merge, deleted with it${pr.moreCommits ? " (the newest)" : ""}:</p><ul class="mcommits">`
      + commits.map(c => `<li><code>${esc(c.sha)}</code> ${esc(c.title)}</li>`).join("") + "</ul>" : "";
    const choice = await ask({title: `Delete ${pr.branch} on GitHub?`,
      sub: `Deletes the remote branch of ${esc(pr.repo)} #${pr.number} only: your local branch and the PR stay.`, body,
      buttons: [{label: "Cancel", value: "cancel"}, {label: "Delete branch", value: "delete", danger: true}], focus: "cancel"});
    if (choice !== "delete") return;
    deleting.add(key); renderPrs();
    const said = await api.post("/api/merged/branch", {repo: pr.repo, pr: pr.number})
      .catch(() => ({ok: false, message: "Not deleted: the dashboard did not answer"}));
    deleting.delete(key);
    toast(said.message || (said.ok ? "Deleted" : "Not deleted"), !said.ok);
    load();
  }
  const buttons = {mergedremove: remove, mergedbranch: deleteBranch};   // bindButtons' data-<name>

  const at = (h, m) => `2026-10-07T${h}:${m}:00Z`;
  const pr = (more = {}) => Object.assign({repo: "api", number: 215, title: "Add the CSV export", url: "https://github.com/acme/api/pull/215",
    author: "lena", authorName: "Lena Kim", mine: false, mergedAt: at("14", "41"), mergedBy: "sam", branch: "feature/export",
    fork: false, branchThere: true, newCommits: [], moreCommits: false, branchState: "there", usedBy: [], refused: null}, more);
  const props = {when: stamp => stamp.slice(11, 16), local: true, keep: "1 day"};
  function draw(el, {list, mine}) {
    el.innerHTML = mine ? `<div class="band mine">${group(list, props)}</div>` : list.map(one => row(one, props)).join("");
    el.querySelectorAll("details.mgroup").forEach(d => { d.open = true; });
  }
  return Object.assign(part("merged", {draw, frame: "merged-frame", states: {
    "in Quiet, its branch there": {list: [pr()]},
    "pushed to after the merge": {list: [pr({newCommits: [{sha: "a1b2c3d", title: "Fix the export's header"}, {sha: "e4f5a6b", title: "Rename the column"}]})]},
    "an open PR on its branch": {list: [pr({branchState: "used", usedBy: [231]})]},
    "a fork's, a long title": {list: [pr({fork: true, branchState: "fork", title: "A very long title that goes on and on about the CSV export and its columns"})]},
    "branch deleted": {list: [pr({branchThere: false, branchState: "deleted"})]},
    "refused": {list: [pr({refused: "Cannot delete this protected branch (HTTP 422)"})]},
    "My PRs' Merged group": {mine: true, list: [pr({mine: true, author: "me"}), pr({mine: true, number: 209, branchState: "deleted", mergedAt: at("09", "05")})]},
  }}), {row, group, shown, bind, buttons});
})();
