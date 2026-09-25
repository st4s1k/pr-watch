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
