// ---------- a pass a Usage tab limit holds: Copy as prompt and Open in my session (bin/heldmine.py) ----------
// Its card says "Waits: week budget · Tue 23:30" (ui/queuerow/); these two let you carry on yourself. buttons(q, pr):
// markup for a queued entry q (its usageWait has the prompt, the line a session runs); copy(button) puts the prompt on
// the clipboard (copyText: the page's); mine(button) opens your own session on the PR (POST /api/usage/mine) and says
// how it went. esc, api, toast: the page's.
const heldPass = (() => {
  const buttons = (q, pr) => {
    if (!q || !q.usageWait) return "";
    const key = esc(`${pr.repo}#${pr.number}`);
    return `<span class="heldact"><button class="linkbtn" data-heldcopy="${esc(q.usageWait.prompt)}" title="The line that starts this review in a session of yours, to paste there">Copy as prompt</button>`
      + `<button class="linkbtn" data-heldmine="${key}" title="Your own Claude session on this PR, in your folder of ${esc(pr.repo)}, started with that line">Open in my session</button></span>`;
  };
  const copy = button => copyText(button.dataset.heldcopy, "the prompt");
  async function mine(button) {
    const answer = await api.post("/api/usage/mine", {key: button.dataset.heldmine});
    toast(answer.message || (answer.ok ? "Your session is open" : "Not opened"), !answer.ok);
  }
  return {buttons, copy, mine};
})();
