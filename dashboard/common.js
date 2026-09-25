/* Shared by the pages: the server inlines it into the <head> of each page that has the COMMON_JS slot
   (index.html, setup.html). The page's own script comes after it, so the names here are the page's too. */

// ---------- pages of a list (Recent) ----------
function pageSlice(items, page, per) {                  // {page (kept inside 1..pages), pages, items on that page}
  const pages = Math.max(1, Math.ceil(items.length / per));
  const at = Math.min(Math.max(1, Math.floor(Number(page)) || 1), pages);
  return {page: at, pages, items: items.slice((at - 1) * per, at * per)};
}
function pageNumbers(page, pages) {                     // [1, null, 4, 5, 6, null, 16]: null is a gap
  if (pages <= 7) return Array.from({length: pages}, (_, i) => i + 1);
  const from = Math.max(2, Math.min(page - 1, pages - 4)), to = Math.min(pages - 1, Math.max(page + 1, 5));
  const list = [1];
  if (from > 2) list.push(null);
  for (let n = from; n <= to; n++) list.push(n);
  if (to < pages - 1) list.push(null);
  list.push(pages);
  return list;
}

// ---------- Buy me a coffee: the maintainer's details from support.json (the server sends them, or null) ----------
const COFFEE_ICON = '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M2.5 6.5h8.5v3.2a3.3 3.3 0 0 1-3.3 3.3H5.8a3.3 3.3 0 0 1-3.3-3.3z"/><path d="M11 7.5h.9a1.7 1.7 0 0 1 0 3.4H11"/><path d="M5.3 1.8c-.6.8.6 1.4 0 2.4M8.2 1.8c-.6.8.6 1.4 0 2.4"/></svg>';
function coffeeBody(support, escape) {                  // the dialog's rows; escape is the page's esc()
  const rows = [["Method", support.method], ["Phone", support.phone]].filter(([, value]) => value);
  return `<dl class="coffee-details">${rows.map(([name, value]) => `<dt>${escape(name)}</dt><dd><span class="value"${name === "Phone" ? ' id="coffeePhone"' : ""}>${escape(value)}</span>${name === "Phone" ? '<button id="coffeeCopy" class="primary">Copy</button>' : ""}</dd>`).join("")}</dl>`
    + '<p class="meta">Thank you! Nothing is sent from this page: it only shows the details.</p>';
}
function coffeeCopy(support, done) {                    // copies the phone; done(ok): the page says how it went
  const fallback = () => {                              // no clipboard access: select it for ⌘C
    try {
      const range = document.createRange(); range.selectNodeContents(document.getElementById("coffeePhone"));
      const sel = getSelection(); sel.removeAllRanges(); sel.addRange(range);
    } catch (e) { /* nothing to select */ }
    done(false);
  };
  try { navigator.clipboard.writeText(support.phone).then(() => done(true), fallback); } catch (e) { fallback(); }
}
