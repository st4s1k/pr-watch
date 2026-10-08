// ---------- a log row: an icon, what happened, under it when and the details (its look: logrow.css) ----------
// Recent's row (.item), for every tab of the Logs sheet: Events, Activity, Errors. One shape of data:
// {icon (its svg), colour (the icon's: blue, green, amber, red, me or none), what, when, at (its time, shown as UTC on
// hover), title, href, external (a GitHub page: a new tab), data ({release: "v1.2.0"} -> data-release), more (HTML
// under the when line: an error's folded detail)}. A row with an href is a link, else a plain row.
const logRow = (() => {
  const attrs = data => Object.entries(data || {}).map(([key, value]) =>
    ` data-${key.replace(/[A-Z]/g, c => "-" + c.toLowerCase())}="${esc(value)}"`).join("");
  function html(row) {
    const inner = `<span class="icon ${row.colour || ""}">${row.icon}</span><div><div class="what">${esc(row.what)}</div>`
      + `<div class="when"${row.at ? ` title="${esc(row.at)} (UTC)"` : ""}>${esc(row.when)}</div>${row.more || ""}</div>`;
    const title = row.title ? ` title="${esc(row.title)}"` : "";
    if (!row.href) return `<div class="item"${title}${attrs(row.data)}>${inner}</div>`;
    const away = row.external ? ' target="_blank" rel="noopener"' : "";
    return `<a class="item" href="${esc(row.href)}"${away}${title}${attrs(row.data)}>${inner}</a>`;
  }
  return {html};
})();
