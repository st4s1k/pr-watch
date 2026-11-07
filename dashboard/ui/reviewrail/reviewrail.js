// ---------- Reviewing now: the step a review is at, written large, over one bar of four sections ----------
// Look A2 (mockups/reviewing-card-calm): four equal sections group the steps, Get ready (Next check, Queue, Get code),
// Read (Lock, Ticket, Code), Find (Find, Comments), Finish (Verdict, Result). A section fills by its done steps (green),
// the running step blue, the rest grey; one label under it, the running one's blue; then what the review waits for.
// The stages are ui/stageline/'s, the steps ui/cardsteps/'s. The page's esc.
const reviewRail = (() => {
  const CLOCK = '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"'
    + ' aria-hidden="true"><circle cx="8" cy="8" r="6"/><path d="M8 4.8V8l2.2 1.4"/></svg>';
  const upper = text => text.charAt(0).toUpperCase() + text.slice(1);
  const STEP = {done: "done", now: "now", wait: ""};     // a stage's state as a step's part (cardSteps.parts: done, now, skip, "")
  const SECTIONS = [["Get ready", 0, 3], ["Read", 3, 6], ["Find", 6, 8], ["Finish", 8, 10]];   // [label, first step, end] of the ten steps

  // a lock read from GitHub may say another count ("step 8 of 8"): cut or padded to six, the cut ones' running step kept
  const fit = list => Array.from({length: 6}, (_, i) => i < 5 ? list[i] || "" : list.slice(5).includes("now") ? "now"
    : list.slice(5).length && list.slice(5).every(part => part === "done") ? "done" : "");

  // the ten steps' parts: Next check, Queue, Get code, the review's six steps, Result
  function steps(stages) {
    const [check, queue, code, review, result] = stages;
    const six = review.state === "now" ? fit(review.parts || []) : Array(6).fill("");
    return [check, queue, code].map(s => STEP[s.state]).concat(six, STEP[result.state]);
  }

  function section([label, from, to], parts) {
    const own = parts.slice(from, to), share = kind => own.filter(part => part === kind).length / own.length * 100;
    const fill = kind => share(kind) ? `<i class="${kind}" style="width:${share(kind)}%"></i>` : "";
    return `<li class="sec ${own.includes("now") ? "now" : own.every(part => part === "done" || part === "skip") ? "done" : "wait"}">`
      + `<span class="strack">${fill("done")}${fill("now")}</span><b>${label}</b></li>`;
  }

  // stages: stageLine.stages() of the PR (a reviewing PR always has them), or null; lock: the PR's lock
  function html(stages, lock = {}) {
    const now = (stages || []).find(s => s.state === "now");
    const big = (lock.detail || "").split(" · ").pop() || (now ? now.words : "");
    const words = esc(upper(big));                      // the sweep (reviewrail.css) holds a second copy in an attribute
    const bar = stages && stages.length ? stages : null;
    const parts = bar ? steps(bar) : [];
    return (big ? `<div class="bigstep"><span class="words">${words}</span><span class="sweep" data-words="${words}" aria-hidden="true"></span></div>` : "")
      + (bar ? `<ol class="secbar" aria-label="Review stages">${SECTIONS.map(one => section(one, parts)).join("")}</ol>` : "")
      + (lock.waiting ? `<div class="waiting">${CLOCK}Waiting for: ${esc(lock.waiting)}</div>` : "");
  }

  return {html};
})();
