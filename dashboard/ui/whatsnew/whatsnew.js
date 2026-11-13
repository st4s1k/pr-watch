// ---------- What's new: release notes, and Earlier releases a page at a time ----------
// GET /api/whatsnew (bin/updates/): {entries, more}, CHANGELOG.md's sections newest first: a release (its
// changes as parts), "Unreleased", or a dated section from before releases. The update dialog shows entries too.
// betas: the versions that are pre-releases (the status's update.betas), each named "v1.79.0 beta" (named()).
const whatsNew = (() => {
  const {html, render, useState, useRef, useEffect} = htmPreact;
  const TAG = /^\*\*(Added|Changed|Fixed|Removed|Security)\*\*(.*)$/i;
  const inline = text => text.split(/(`[^`]+`|\*\*[^*]+\*\*)/).map(bit => /^`.+`$/.test(bit) ? html`<code>${bit.slice(1, -1)}</code>`
    : /^\*\*.+\*\*$/.test(bit) ? html`<strong>${bit.slice(2, -2)}</strong>` : bit);   // tiny markdown: `code`, **bold**
  const bullets = lines => lines.length ? html`<ul>${lines.map(line => {
    const bullet = line.replace(/^\s*[-*]\s+/, ""), tag = bullet.match(TAG);
    return tag ? html`<li><span class=${"tag " + tag[1].toLowerCase()}>${tag[1]}</span><span class="text">${inline(tag[2].trimStart())}</span></li>`
      : html`<li><span class="text">${inline(bullet)}</span></li>`;
  })}</ul>` : null;
  const named = (version, betas) => (betas || []).includes(version) ? `${version} beta` : version;
  const entry = (e, betas) => html`<div class="entry" key=${e.title} tabindex="-1">
    <div class="etitle">${named(e.title, betas)}</div>
    <div class="emeta">${e.date || (e.version ? "" : "not in a release yet")} ${e.sha ? html`<span class="sha">${e.sha.slice(0, 7)}</span>` : ""}</div>
    ${bullets(e.lines || [])}${(e.parts || []).map(part => html`<div class="ptitle">${part.title}</div>${bullets(part.lines)}`)}
  </div>`;

  // entries: shown first; more: Earlier releases has something after them; each press reads the next page
  function Releases({entries, more, empty, betas}) {
    const [older, setOlder] = useState([]), [left, setLeft] = useState(more), [busy, setBusy] = useState(false);
    const [said, setSaid] = useState(""), [came, setCame] = useState(-1), box = useRef(null);
    const all = entries.concat(older);
    useEffect(() => { if (came >= 0) box.current.children[came].focus(); }, [came]);   // the button went: to what came
    async function earlier() {                           // the button stays enabled while it reads: it keeps the focus
      if (busy) return;
      setBusy(true); setSaid("");
      const got = await releases({before: all[all.length - 1].title});
      setBusy(false);
      if (!got.ok) { setSaid(`Earlier releases could not be read: ${got.message}`); return; }
      if (!got.entries.length) setSaid("No earlier releases.");
      if (!got.more) setCame(all.length);                  // the first that came, or that note
      setOlder(older.concat(got.entries)); setLeft(got.more);
    }
    if (!all.length) return html`<p class="meta">${empty}</p>`;
    return html`<div class="releases" ref=${box}>${all.map(e => entry(e, betas))}
      ${said ? html`<p class="meta" tabindex="-1">${said}</p>` : ""}
      ${left ? html`<button type="button" class="linkbtn earlier" onClick=${earlier} aria-busy=${busy}>${busy ? "Reading…" : "Earlier releases"}</button>` : ""}
    </div>`;
  }

  // {since | at | before}: {ok, entries, more}; a page that lost its server: ok false, with why
  const releases = params => api.get("/api/whatsnew", params).catch(() => ({ok: false, entries: [], more: false, message: "the dashboard did not answer"}));
  // the release an update's actions.log line went to ("pr-watch auto-updated v1.2.0 -> v1.3.0 (app): …"), or null
  const releaseOf = text => (String(text || "").match(/\bupdated \S+ -> (v\d+\.\d+\.\d+)\b/) || [])[1] || null;

  const draw = (el, props) => render(html`<${Releases} ...${props}/>`, el);
  const note = (title, lines, more) => Object.assign({version: title, date: "2026-10-03", title, lines: [], parts: [{title: "A change", lines}]}, more);
  const two = [note("v1.64.0", ["- **Added** Rebase now, after a question."]), note("v1.63.0", ["- **Changed** `bin/`: **job files**.",
    "- **Fixed** A long line that wraps over the width of the dialog and goes on.",
    "- **Fixed** A test name breaks inside the note: `test_a_features_file_runs_its_own_tests_its_old_module_those_that_import_it`."])];
  return Object.assign(part("whatsnew", {kind: "dialog", note: "Release notes.", draw, frame: "panel wn-frame", states: {
    "since the last one seen": {entries: two, more: true},
    "a beta": {entries: two, more: false, betas: ["v1.64.0"]},
    "a checkout": {entries: [note("Unreleased", ["- **Added** Not released yet."], {version: null, date: null}),
      note("Before releases", [], {version: null, sha: "eba7107", parts: []})], more: false},
    "none": {entries: [], more: false, empty: "No changelog entry for this version."},
  }}), {releases, releaseOf, named});
})();
