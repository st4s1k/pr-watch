// ---------- Merged PRs: a day on the page, in violet (bin/merged/; state.merged: {prs: others', mine: yours}) ----------
// The acts on a line of ui/mergedlist/'s lists (others' on All, yours on My PRs): its title opening it on GitHub; no
// Review now, no queue, no channel. × takes it off this page (nothing on GitHub); Delete branch, red and only on the
// Mac, asks first in the Shut down dialog's layout and deletes its head branch on GitHub. Not offered for a fork's
// branch, nor for one an open PR is on, based on it or opened from it (GitHub would close that PR: the hover names
// it). The page's esc, ask, toast, load and renderPrs.
const mergedUi = (() => {
  const keyOf = pr => `${pr.repo}#${pr.number}`;
  const removed = new Set();                            // × pressed: gone at once, before the server's answer
  const deleting = new Set();                           // Delete branch sent, the answer not in yet (or many)

  const commitsWord = pr => {                           // "2 new commits": pushed on the branch after the merge
    const n = (pr.newCommits || []).length;
    return n ? `${n}${pr.moreCommits ? "+" : ""} new commit${n === 1 && !pr.moreCommits ? "" : "s"}` : "";
  };
  function branchButton(pr, local) {                    // Delete branch, or what stands for it
    if (!local || pr.branchState === "fork" || pr.branchState === "deleted") return "";
    const key = esc(keyOf(pr)), more = commitsWord(pr);
    if (pr.branchState === "used") {
      const one = pr.usedBy.length === 1, prs = pr.usedBy.map(n => `#${n}`).join(", ");
      return `<span class="mused" title="${esc(`${prs} ${one ? "is" : "are"} open on ${pr.branch}: deleting it would close ${one ? "that PR" : "those PRs"} on GitHub.`)}">`
        + `<button class="danger mbranch" disabled>Delete branch</button></span>`;
    }
    if (deleting.has(keyOf(pr))) return `<button class="danger mbranch" disabled>Deleting…</button>`;
    return `<button class="danger mbranch" data-mergedbranch="${key}" title="${esc(`Deletes ${pr.branch} on GitHub, after it asks; your local branch and the PR stay`)}">Delete branch${more ? ` · ${more}` : ""}</button>`;
  }
  function acts(pr, local) {                            // Delete branch · ×
    return `<span class="acts">${branchButton(pr, local)}<button class="linkbtn mx" data-mergedremove="${esc(keyOf(pr))}"`
      + ` title="Remove: takes it off this page; nothing changes on GitHub" aria-label="Remove ${esc(keyOf(pr))} from this page">×</button></span>`;
  }
  const refused = pr => pr.refused ? `<div class="mline bad">${esc(pr.branch)} not deleted: ${esc(pr.refused)}</div>` : "";   // its branch
  const title = pr => `<a class="title" href="${esc(pr.url)}" target="_blank" rel="noopener" title="${esc(pr.title)}">${esc(pr.title)}</a>`;
  const shown = (list, tab) => (list || []).filter(pr => !removed.has(keyOf(pr)) && (!tab || tab === "all" || pr.repo === tab));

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
  const hide = (keys, on) => keys.forEach(key => on ? removed.add(key) : removed.delete(key));       // Clear all
  const busy = (keys, on) => keys.forEach(key => on ? deleting.add(key) : deleting.delete(key));     // Delete merged branches…

  const at = (h, m) => `2026-10-07T${h}:${m}:00Z`;
  const pr = (more = {}) => Object.assign({repo: "api", number: 215, title: "Add the CSV export", url: "https://github.com/acme/api/pull/215",
    author: "lena", authorName: "Lena Kim", mine: false, mergedAt: at("14", "41"), mergedBy: "sam", branch: "feature/export",
    fork: false, branchThere: true, newCommits: [], moreCommits: false, branchState: "there", usedBy: [], refused: null}, more);
  return {keyOf, acts, title, refused, commitsWord, shown, buttons, hide, busy, fixture: pr, at};   // the fixture: ui/mergedlist/'s gallery
})();
