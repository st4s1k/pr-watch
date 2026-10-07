// ---------- a followed log: the Logs sheet's Events and Errors tabs ----------
// GET /api/logs (dashboard/logread.py): the last 1000 entries first, Show older for the ones before them, and while
// its tab shows, the lines written since the last answer (follow(), every few seconds). Grouped by day under Today,
// Yesterday or the day in full, newest at the bottom; Follow new lines keeps the view there and scrolling up pauses
// it. The tab's own filters (spec.bar, spec.shows) stay as they are while another tab shows. The foot names the file
// and its lines, and Show the file in Finder (on the Mac itself) is the second way to it.
const logFollow = (() => {
  const MONTHS = "Jan Feb Mar Apr May Jun Jul Aug Sept Oct Nov Dec".split(" ");
  const DAYS = "Sunday Monday Tuesday Wednesday Thursday Friday Saturday".split(" ");
  const two = n => String(n).padStart(2, "0");
  const dayKey = d => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
  const clock = iso => (d => two(d.getHours()) + ":" + two(d.getMinutes()))(new Date(iso));   // 18:18: the day is the heading's
  // the day's heading, by the pages' date rule: Today, Yesterday, then the day in full: Friday 25 Sept (the year when
  // it is another)
  function dayName(d, now) {
    const today = new Date(now || Date.now()), midnight = t => new Date(t).setHours(0, 0, 0, 0);
    const days = Math.round((midnight(today) - midnight(d)) / 86400000);
    if (!days) return "Today";
    if (days === 1) return "Yesterday";
    return `${DAYS[d.getDay()]} ${d.getDate()} ${MONTHS[d.getMonth()]}${d.getFullYear() === today.getFullYear() ? "" : " " + d.getFullYear()}`;
  }

  // spec: {name ("events", "errors": /api/logs?name=), file (its file's name), pane (its element), bar (its filters'
  // HTML), shows(entry) (they let it through), fill(entries) (their options, from what was read), row(entry, time)
  // (logRow's fields), nothing (an empty file's words)}. deps: {toast, local (the page is on the Mac itself), changed
  // (after each read)}. Ids: <name>Follow, <name>List, <name>Foot, <name>Reveal, <name>Older.
  function create(spec, deps) {
    const id = part => spec.name + part, $ = part => document.getElementById(id(part));
    let lines = [], end = 0, older = false, total = 0, failed = false, file = spec.file, folder = "";
    let turn = 0, loading = false, loaded = false, polling = false, olderBusy = false;
    spec.pane.innerHTML = `<div class="errbar lbar"><span class="lfilters">${spec.bar}</span><span class="spacer"></span>
        <label title="New lines appear as they are written, and the view stays at the bottom. Scrolling up pauses it."><input type="checkbox" id="${id("Follow")}" checked> Follow new lines</label></div>
      <div class="llist" id="${id("List")}" role="log" aria-live="off"></div>
      <div class="lfoot"><span id="${id("Foot")}"></span><span class="spacer"></span>
        <button class="linkbtn" id="${id("Reveal")}" title="The file itself, in Finder: to copy it or open it in another app">Show the file in Finder</button></div>`;

    const atBottom = () => { const b = $("List"); return b.scrollHeight - b.scrollTop - b.clientHeight < 24; };
    const toBottom = () => { const b = $("List"); b.scrollTop = b.scrollHeight; };
    function render(keep) {                             // keep: the view's distance from the bottom (Show older)
      const box = $("List"), shown = lines.filter(spec.shows), groups = [];
      for (const entry of shown) {
        const d = new Date(entry.at), key = dayKey(d);
        if (!groups.length || groups[groups.length - 1].key !== key) groups.push({key, name: dayName(d), items: []});
        groups[groups.length - 1].items.push(entry);
      }
      const top = box.scrollTop;
      box.innerHTML = (older ? `<button class="older" id="${id("Older")}"${olderBusy ? " disabled" : ""}>Show older</button>` : "")
        + (shown.length ? groups.map(g => `<section class="lday"><h3>${esc(g.name)}</h3>`
            + g.items.map(entry => logRow.html(spec.row(entry, clock(entry.at)))).join("") + "</section>").join("")
          : `<div class="errempty">${lines.length ? "Nothing matches these filters." : loading ? "Loading…"
            : !loaded ? "The dashboard did not answer. It is asked again in a moment." : esc(spec.nothing)}</div>`);
      if (older) $("Older").onclick = showOlder;
      if (keep !== undefined) box.scrollTop = box.scrollHeight - box.clientHeight - keep;
      else if ($("Follow").checked) toBottom();
      else box.scrollTop = top;
      foot();
    }
    function foot() {
      $("Foot").textContent = `${file} · ${total} ${total === 1 ? "line" : "lines"} · newest at the bottom`
        + (failed ? " · the dashboard did not answer" : "");
      $("Foot").classList.toggle("bad", failed);
      deps.changed();                                   // the sheet's path line and count follow
    }
    async function ask(query) {
      const data = await api.get("/api/logs", Object.assign({name: spec.name}, query));
      if (!data || !Array.isArray(data.lines)) throw new Error("no lines");
      file = data.file; folder = data.path ? data.path.slice(0, -data.file.length - 1) : folder;
      return data;
    }
    function took(data) { lines = data.lines; end = data.end; older = data.older; total = data.total; spec.fill(lines); }
    async function load() {                             // the last 1000 lines
      const mine = ++turn;                              // an answer for an earlier load is dropped
      lines = []; end = 0; older = false; total = 0; loaded = false; loading = true;
      render();
      try {
        const data = await ask({});
        if (mine !== turn) return;
        took(data); failed = false; loaded = true;
      } catch (e) { if (mine === turn) failed = true; }
      if (mine === turn) { loading = false; render(); }
    }
    async function follow() {                           // the lines written since the last answer, one ask at a time
      if (loading || polling) return;
      if (!loaded) return load();                       // the first load failed: that again, not the file from its start
      const mine = turn;
      polling = true;
      try {
        const data = await ask({after: end});
        if (mine !== turn) return;
        failed = false;
        if (data.reset) { took(data); render(); return; }
        end = data.end;
        if (data.lines.length) { lines = lines.concat(data.lines); total += data.lines.length; spec.fill(lines); render(); } else foot();
      } catch (e) { if (mine === turn) { failed = true; foot(); } }
      finally { polling = false; }
    }
    async function showOlder() {
      if (!lines.length || !older || olderBusy) return;
      const mine = turn, box = $("List"), keep = box.scrollHeight - box.clientHeight - box.scrollTop;
      olderBusy = true; $("Older").disabled = true;
      try {
        const data = await ask({before: lines[0].n});
        if (mine !== turn) return;
        lines = data.lines.concat(lines); older = data.older; spec.fill(lines);
      } catch (e) { if (mine === turn) failed = true; }
      finally { olderBusy = false; }
      if (mine === turn) render(keep);
    }
    function shown() {                                  // its tab came up: read at once, at the bottom while it follows
      if (!loaded && !loading) load(); else { if ($("Follow").checked) toBottom(); follow(); }
    }

    spec.pane.querySelector(".lfilters").addEventListener("input", () => render());   // a filter: the rows again
    spec.pane.querySelector(".lfilters").addEventListener("change", () => render());
    $("Follow").onchange = () => { if ($("Follow").checked) toBottom(); };
    $("List").addEventListener("scroll", () => { if ($("Follow").checked && !atBottom()) $("Follow").checked = false; });
    $("Reveal").hidden = !deps.local;                  // Finder is on the Mac, not the phone
    $("Reveal").onclick = async () => {
      const answer = await api.post("/api/action", {action: "reveal-log", name: spec.name}).catch(() => ({message: "The dashboard did not answer"}));
      deps.toast(answer.message || "Shown in Finder", !answer.ok);
    };
    foot();
    return {shown, follow, showOlder, atBottom, total: () => total, count: () => loaded ? total : null,
            path: () => folder ? `From ${file} in ${folder}` : ""};
  }
  return {create, dayName};
})();
