// ---------- Activity: what pr-watch did under your name, newest first: the Logs sheet's Activity tab ----------
// GET /api/activity: actions.log, settings.log and the review passes, a page at a time, filtered on the server (Kind,
// Repo; actions.log only grows); over the list the numbers of the week per kind of session and model
// (ui/modelweek/). A review pass's row opens its PR, a settings change Settings, an update its release in What's new.
// The foot, as the other tabs': how many in all (the filters aside) and "newest first"; the rest scrolls above it.
const activityTab = (() => {
  const KINDS = {guard: ["Old Stale-main guard", "", "lock"], review: ["Review passes", "blue", "eye"],
    update: ["Updates", "green", "update"], config: ["Settings changed", "", "gear"]};
  const $ = id => document.getElementById(id);
  let deps = null, data = null, page = 1, paged = false;

  function row(item) {
    const [, colour, icon] = KINDS[item.kind] || ["", "", "dot"];
    const shape = {icon: deps.icons[icon], colour, what: item.text, when: deps.whenAgo(item.at), at: item.at,
      title: item.detail || item.text};
    if (item.url) return logRow.html(Object.assign(shape, {href: item.url, external: true}));
    const release = item.kind === "update" && whatsNew.releaseOf(item.detail || item.text);   // the log's own line
    if (release) return logRow.html(Object.assign(shape, {href: "#whatsnew", data: {release}}));
    const open = {config: "settings", update: "whatsnew"}[item.kind];
    return logRow.html(open ? Object.assign(shape, {href: "#" + open, data: {actOpen: open}}) : shape);
  }
  function draw() {
    dropdown.filter($("actKind"), Object.keys(KINDS).filter(k => k !== "guard" || data.kinds[k] || $("actKind").value === k)   // the old guard's: only while it has lines
      .map(k => [k, `${KINDS[k][0]} (${data.kinds[k] || 0})`]));
    dropdown.filter($("actRepo"), (data.repos || []).map(r => [r, r]));
    modelWeek.draw($("actModels"), {lines: data.models});   // ui/modelweek/
    const filtered = !!($("actKind").value || $("actRepo").value), saved = deps.remember();
    $("actList").innerHTML = data.items.length ? data.items.map(row).join("") : `<div class="errempty">${filtered
      ? "Nothing matches these filters." : "Nothing yet. Each review pass, update and settings change shows here."}</div>`;
    $("actList").querySelectorAll("[data-act-open]").forEach(a => a.onclick = e => {
      e.preventDefault();
      if (a.dataset.actOpen === "settings") deps.openSettings(); else deps.showWhatsNew();
    });
    deps.openRelease($("actList"));
    const all = Object.values(data.kinds).reduce((sum, n) => sum + n, 0);   // the whole log, as the other tabs' feet
    $("actFoot").textContent = `${all} ${all === 1 ? "action" : "actions"} · newest first`;
    pager.into($("actPager"), {page: data.page, pages: data.pages, attr: "data-act-page",   // ‹ 1 2 ›, as Recent's (ui/pager/)
      onPage: n => { page = n; paged = true; void load(); }});
    if (!paged) deps.keepFocus(saved);                  // a page asked for: the pager keeps the keyboard
    else if ($("actPager").hidden) deps.title().focus();   // its pages went: on the sheet's title
    paged = false;
    deps.changed();
  }
  async function load() {                               // one page, filtered on the server
    try {
      const got = await api.get("/api/activity", {kind: $("actKind").value, repo: $("actRepo").value, page});
      if (data && JSON.stringify(got) === JSON.stringify(data) && !paged) return;
      data = got; page = got.page; draw();
    } catch (failure) {
      if (!data) $("actList").innerHTML = '<div class="errempty">The dashboard did not answer.</div>';
    }
  }

  // el: its pane. given: the page's {icons, whenAgo, remember, keepFocus, openRelease,
  // openSettings (the sheet closes first), showWhatsNew, title (the sheet's title: the focus when the pager goes),
  // changed (the sheet's path line follows)}
  function mount(el, given) {
    deps = given;
    el.innerHTML = `<div class="lscroll"><div class="errbar">
        <label>Kind <button type="button" class="ddbox" id="actKind"></button></label>
        <label>Repo <button type="button" class="ddbox" id="actRepo"></button></label></div>
      <div id="actModels"></div><nav class="pager" id="actPager" aria-label="Activity pages" hidden></nav>
      <div class="logrows" id="actList" aria-live="polite"></div></div>
      <div class="lfoot"><span id="actFoot"></span></div>`;
    ["actKind", "actRepo"].forEach(id => { dropdown.filter($(id), []); $(id).onchange = () => { page = 1; void load(); }; });   // ui/dropdown/
  }
  return {mount, load, row, data: () => data,
          path: () => data && data.path ? `From actions.log, settings.log and the review marks in ${data.path}` : ""};
})();
