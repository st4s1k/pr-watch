// ---------- My PRs: the band as prw draws it ----------
// prw writes the band's heading, its note and each card's row, open or folded (GET /my-prs: crates/features/pages/
// src/mine.rs, templates/my_prs.html). html() gives it with the page's own parts in its four places, the ones prw does
// not draw yet. The page puts it in place itself (ui/inplace/), not htmx: a swap makes every node new, so a card's
// scroll and typed text would reset while page parts still sit in it. A new read of the status asks for the band
// again. fold(key, open) is a press on a card's row, a link's card or a refused Review now: prw keeps it (a restart
// and the phone show the card as you left it) and answers the band. With a part (the Not ready fold, its optional
// checks, a row of it) the press is that part's. The asks go out one at a time, in order, so a
// press is kept before the band is read again. An answer that is no band (an error's words) leaves the last one. The
// newest answer draws (the page's renderPrs, your scroll held: ui/scrollhold/); settled() says no ask is out, so what
// is drawn is prw's last word. The page's api.
const mineBand = (() => {
  let text = "", read = null, asks = 0, answered = 0, last = Promise.resolve();   // the band as last answered; the status it was asked for; the asks sent and answered; the ask before

  function take(ask) {
    const mine = ++asks;
    last = last.then(ask).catch(() => "").then(html => {
      if (html.includes('class="band mine"')) text = html;
      answered = mine;
      if (mine === asks) scrollHold.keep(renderPrs);
    });
  }

  const fold = (key, open, part = "") => take(() => api.form("/my-prs/fold", Object.assign({key, open: open ? 1 : 0}, part && {part})));
  const settled = () => answered === asks;

  // state: the page's, a new one asks again. title, summary, merged: HTML for those places. cards(rows): the HTML of
  // prw's cards (rows: their elements, in the band's order) with the page's parts; with no PR prw's own line stays.
  // "" before the first answer
  function html(state, {title, summary, merged, cards}) {
    if (state !== read) { read = state; take(() => api.html("/my-prs")); }
    const band = document.createElement("template");
    band.innerHTML = text;
    if (!band.content.firstElementChild) return "";
    const place = name => band.content.querySelector(`[data-mine-slot="${name}"]`), rows = place("cards"), own = [...rows.querySelectorAll(".minecard")];
    rows.outerHTML = cards(own) || (own.length ? "" : rows.innerHTML);
    place("title").outerHTML = title; place("summary").outerHTML = summary; place("merged").outerHTML = merged;
    return band.innerHTML;
  }

  return {html, fold, settled};
})();
