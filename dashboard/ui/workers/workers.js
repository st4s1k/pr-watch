// ---------- a review queue's workers: the ring on its head, the question before more (dashboard/workerask.py) ----------
const workerUi = (() => {
  function ring(n, busy) {                              // one arc per worker, busy blue, free grey; narrower gaps past 5
    const r = 15, c = 2 * Math.PI * r, gap = n > 1 ? (n > 5 ? 2 : 3) : 0, seg = c / n;
    let arcs = "";
    for (let i = 0; i < n; i++) arcs += `<circle class="${i < busy ? "busy" : "free"}" cx="20" cy="20" r="${r}" fill="none" stroke-width="5"`
      + ` stroke="${i < busy ? "var(--blue)" : "var(--grey-bg)"}" stroke-dasharray="${(seg - gap).toFixed(2)} ${(c - seg + gap).toFixed(2)}"`
      + ` stroke-dashoffset="${(-i * seg).toFixed(2)}" transform="rotate(-90 20 20)"/>`;
    return `<svg viewBox="0 0 40 40" aria-hidden="true">${arcs}</svg>`;
  }
  const cost = ({reviews, mb, of}, least, esc) => `<div class="costline">` + (mb == null
    ? `Each review here used: not known yet.<small>Fewer than ${least} ${esc(reviews)} so far.</small>`
    : `Each review here used about <b>${mb} MB</b> on this Mac.<small>The average of the last ${of} ${esc(reviews)}.</small>`) + "</div>";
  async function raise(a, {ask, esc, when}) {          // the answer's "ask", with the page's ask(): true on its yes
    const note = a.always ? `Past ${a.past} this asks every time.`
      : `A yes keeps this quiet until ${when(a.quietUntil)}; a higher number asks again after that.`;
    return await ask({title: a.title, sub: esc(a.sub), body: (a.costs || []).map(c => cost(c, a.least, esc)).join(""),
      buttons: [{html: `<span class="left">${esc(note)}</span>`}, {label: "Cancel", value: "cancel"},
        {label: a.yes, value: "go", primary: true}], focus: "cancel"}) === "go";
  }
  return {ring, raise};
})();
