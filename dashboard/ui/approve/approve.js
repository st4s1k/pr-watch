// ---------- Approve on a Ready for your approval card, and on its row in the panel: your approval, at the reviewed head ----------
// locks: the page's presses still out ("approve:api#209" while its answer is not in). The page's esc.
const approveButton = (() => {
  function html(pr, locks) {
    const key = `${pr.repo}#${pr.number}`;
    return pr.turn === "ready" ? `<button class="linkbtn approve" data-approve="${esc(key)}" data-head="${esc(pr.head)}" ${locks.has("approve:" + key) ? "disabled" : ""} title="Post your approval of ${esc(pr.head)}, the head its review found nothing outstanding in. A new push takes this away.">Approve</button>` : "";
  }
  return {html};
})();
