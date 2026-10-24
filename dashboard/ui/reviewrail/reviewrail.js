// ---------- Reviewing now: the step a review is at, written large, over one bar of its five stages ----------
// Look A (mockups/redesign-rows, specs/applook-rows.md point 4): the current step large ("Looking for problems in 12
// files"), then one segmented bar, a part per stage (Next check, Queue, Get code, Review, Result), the running Review
// split in its steps: done green, the current one lit blue; each part's name and words under it; last, on a line of
// its own, what the review waits for. The stages are ui/stageline/'s, the steps ui/cardsteps/'s. The page's esc.
const reviewRail = (() => {
  const CLOCK = '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"'
    + ' aria-hidden="true"><circle cx="8" cy="8" r="6"/><path d="M8 4.8V8l2.2 1.4"/></svg>';
  const upper = text => text.charAt(0).toUpperCase() + text.slice(1);
  const stepWords = lock => [lock.name, `step ${lock.step} of ${lock.of || 6}`].filter(Boolean).join(", ");   // "Find, step 4 of 6"

  function stage(s, lock) {                             // a stage's part of the bar, its name and words
    const split = s.state === "now" && (s.parts || []).length > 1;
    const words = split && lock.step && lock.detail ? stepWords(lock) : s.words;   // the large line says the detail
    return `<li class="stg ${s.state === "res" ? `res ${s.tone}` : s.state}${split ? " split" : ""}">`
      + `<span class="bar">${split ? cardSteps.segments(s.parts) : ""}</span><b>${esc(s.name)}</b><small>${esc(words || "")}</small></li>`;
  }

  // stages: stageLine.stages() of the PR (a reviewing PR always has them), or null; lock: the PR's lock
  function html(stages, lock = {}) {
    const now = (stages || []).find(s => s.state === "now");
    const big = (lock.detail || "").split(" · ").pop() || (now ? now.words : "");
    const words = esc(upper(big));                      // the sweep (reviewrail.css) holds a second copy in an attribute
    return (big ? `<div class="bigstep"><span class="words">${words}</span><span class="sweep" data-words="${words}" aria-hidden="true"></span></div>` : "")
      + (stages ? `<ol class="rail" aria-label="Review stages">${stages.map(s => stage(s, lock)).join("")}</ol>` : "")
      + (lock.waiting ? `<div class="waiting">${CLOCK}Waiting for: ${esc(lock.waiting)}</div>` : "");
  }

  return {html};
})();
