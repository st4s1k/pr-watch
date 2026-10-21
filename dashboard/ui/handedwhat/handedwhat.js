// ---------- A handed change's words on the card: Solve's conflict as a count, a fold of names and one command ----------
// Solve's text (bin/solveconflict.py text()) is "<what to do> It conflicts in <paths>. <notes> Run exactly: <command>".
// On the card the paths are names in a fold under "conflicts in N files" (the path on hover), the command is on its own
// line with its shas short (the full one on hover); the hand's full text stays for the session. Any other change is shown as it is.
const handedWhatUi = (() => {
  const FILES = / It conflicts in (\S+(?:, \S+)*?)\.(?= |$)/, RUN = / Run exactly: (.+)$/, SHA = /\b[0-9a-f]{40}\b/g;
  const name = path => path.split("/").pop();
  function html(what) {
    const files = what.match(FILES), run = what.match(RUN);
    if (!files && !run) return `<div>${esc(what)}</div>`;
    const paths = files ? files[1].split(", ") : [];
    const said = what.replace(RUN, "").replace(FILES, "");
    return `<div>${esc(said)}</div>`
      + (paths.length ? `<details class="mofold mohfiles" data-mofold="hand files ${esc(what.length)}"><summary>conflicts in ${paths.length} file${paths.length > 1 ? "s" : ""}</summary><ul>${
        paths.map(p => `<li title="${esc(p)}">${esc(name(p))}</li>`).join("")}</ul></details>` : "")
      + (run ? `<code class="mohrun" title="${esc(run[1])}">${esc(run[1].replace(SHA, sha => sha.slice(0, 7)))}</code>` : "");
  }
  return {html};
})();
