// ---------- the tour's example: what a stop with nothing of its own shows in its place ----------
// Drawn by the page's own functions from fixed data (ui/tourchapters/), tagged Example, inert, its links and actions
// taken out, for its stop only: gone when the tour moves on or ends. Whether a stop needs one: the page's tourExample.
const tourSample = (() => {
  const fromHtml = html => { const box = document.createElement("div"); box.innerHTML = html.trim(); return box.firstElementChild; };

  function clear(stop) {                                // every example but stop's (its title; "": all of them)
    document.querySelectorAll(".tourex").forEach(el => { if (!stop || el.dataset.stop !== stop) el.remove(); });
  }
  // the stop's example, once: put by example.put (a band among the bands), else first in example.in (before its
  // "nothing here" line); its tag after its repo, or example.tagAfter
  function show(step) {
    if (document.querySelector(".tourex")) return;
    const drawn = step.example.draw(), sample = typeof drawn === "string" ? fromHtml(drawn) : drawn;
    for (const el of [sample, ...sample.querySelectorAll("*")]) {   // nothing in it leads anywhere or does anything; a
      for (const attr of [...el.attributes]) if (/^(data-(?!part$)|href$|id$|target$)/.test(attr.name)) el.removeAttribute(attr.name);   // part keeps its name
    }
    sample.classList.add("tourex"); sample.dataset.stop = step.title; sample.inert = true;
    const tag = document.createElement("span"); tag.className = "tag extag"; tag.textContent = "Example";
    const at = sample.querySelector(step.example.tagAfter || ".byline > .repo");   // tagAfter: a row of its own shape (the panel's)
    at ? at.after(tag) : (sample.querySelector(".what, .sname, .emsg") || sample).append(" ", tag);
    if (step.example.put) { step.example.put(sample); return; }
    const into = document.querySelector(step.example.in), empty = into.querySelector(":scope > .clear, :scope > .item");
    empty ? empty.before(sample) : into.append(sample);
  }

  return {fromHtml, clear, show};
})();
