// ---------- Approve on a Ready for your approval card, and on its row in the panel: your approval, at the reviewed head ----------
// Approve again, on the card alone: its review's findings stand and its lock took your approval at that head out of
// GitHub's count (pr.approvalDropped), while no review runs on it. gone() is the line that says so, in amber; the press
// is the same (/api/approve).
// locks: the page's presses still out ("approve:api#209" while its answer is not in). The page's esc.
const approveButton = (() => {
  const button = (pr, locks, label, title, cls = "") => {
    const key = `${pr.repo}#${pr.number}`;
    return `<button class="linkbtn approve${cls}" data-approve="${esc(key)}" data-head="${esc(pr.head)}" ${locks.has("approve:" + key) ? "disabled" : ""} title="${esc(title)}">${label}</button>`;
  };
  function html(pr, locks) {
    return pr.turn === "ready" ? button(pr, locks, "Approve", `Post your approval of ${pr.head}, the head its review found nothing outstanding in. A new push takes this away.`) : "";
  }
  function again(pr, locks) {
    return pr.approvalDropped && !["ready", "reviewing"].includes(pr.turn) ? button(pr, locks, "Approve again", `Post your approval of ${pr.head} again, over the findings that stand. A new push takes this away.`, " again") : "";
  }
  function gone(pr) {
    return pr.approvalDropped ? `<div class="bgline gone"><span class="result amber">Your approval of ${esc(pr.approvalDropped)} was dropped by this review: its findings stand</span></div>` : "";
  }
  return {html, again, gone};
})();
