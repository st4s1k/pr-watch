// ---------- the question when a press sends a PR to the front of a queue whose workers are all busy ----------
// (bin/busyfront.py: Go first, Review now, a drag to the top, Resume) "All 2 PR-review workers are busy · Start web #78
// now?": Pause <the review that started by itself last> and start it (focused), Add another worker and start it, or
// Wait at the front; "Do this every time" keeps the answer (auto_review.when_busy; Settings → Reviews changes it
// back). Cancel leaves it at the front, as Wait. The panel asks in its rows, as its other questions (ask()). An added
// worker past 4 still asks the workers' own question, with its cost (ui/workers/); with "add" kept (q.kept), only that.
const busyAsk = (() => {
  const ORDER = ["pause", "add", "wait"];
  async function answer(q, {ask, esc, finish, panel}) {   // the three answers and "Do this every time": [how, keep]
    const options = ORDER.filter(how => q[how]).map(how => Object.assign({how}, q[how]));
    const always = '<label class="busyalways left"><input type="checkbox" id="busyAlways"> Do this every time</label>';
    const asked = ask({title: q.title, sub: esc(q.sub), focus: "cancel",
      body: panel ? "" : `<div class="busyopts">${options.map(o => `<button type="button" class="busyopt" data-how="${o.how}">`
        + `<b>${esc(o.title)}</b><span>${esc(o.text)}</span></button>`).join("")}</div>`,
      buttons: [...(panel ? options.map((o, i) => ({label: o.title, value: o.how, primary: !i})) : []), {html: always},
        {label: "Cancel", value: "cancel"}]});
    if (!panel) document.querySelectorAll("#dlgBody [data-how]").forEach((b, i) => {   // the boxes answer as buttons do
      b.onclick = () => finish(b.dataset.how);
      if (!i) b.focus();
    });
    const how = await asked, box = document.getElementById("busyAlways");
    return [how, !!(box && box.checked)];
  }
  async function choose(q, helpers) {
    const {ask, esc, act, raise, when} = helpers, [how, keep] = q.kept ? [q.kept, false] : await answer(q, helpers);
    if (!ORDER.includes(how)) return;                   // Cancel: it stays at the front
    const [repo, pr] = q.key.split("#"), extra = {repo, pr: Number(pr), how, always: keep};
    const body = await act("review-busy", null, extra);
    if (body && body.ask && await raise(body.ask, {ask, esc, when})) await act("review-busy", null, Object.assign(extra, {ack: true}));
  }
  return {choose};
})();
