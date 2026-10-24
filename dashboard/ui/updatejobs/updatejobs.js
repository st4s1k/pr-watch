// ---------- Update jobs: what Update does to the jobs that run, asked before it installs a release that changes them ----------
// The answer of POST /api/update {"jobs": "ask"} (bin/updates/hold.py): {release, from, changes, running}. The dialog
// in the Shut down dialog's technical layout: muted labels in one column, the choice as two rows, "finish" checked.
const updateJobs = (() => {
  const {html, render} = htmPreact;
  const them = running => running.length === 1 ? "the review" : "the reviews";
  const WORDS = {one: {end: "ends", stop: "stops as Stop on its card", it: "it"}, more: {end: "end", stop: "stop as Stop on their cards", it: "them"}};

  function UpdateJobs({release, from, changes, running}) {
    const say = WORDS[running.length === 1 ? "one" : "more"];
    return html`<div class="ujobs">
      <span class="k">Changes</span><span>${changes.join(" · ")}</span>
      <span class="k">Running</span><span>${running.map(line => html`<span class="line">${line}</span>`)}</span>
      <label class="k"><input type="radio" name="ujobs" value="finish" checked/> finish on ${from}</label>
      <span class="meta">${`the update installs now; ${them(running)} ${say.end} on the old files, kept until then`}</span>
      <label class="k"><input type="radio" name="ujobs" value="stop"/> stop</label>
      <span class="meta">${`${them(running)} ${say.stop}; Review now starts ${say.it} again on ${release}`}</span>
    </div>`;
  }

  const draw = (el, props) => render(html`<${UpdateJobs} ...${props}/>`, el);

  // Asks with the page's ask() (and esc()): "finish", "stop", or null (Cancel). The panel asks in its own rows.
  async function choose(asked, {ask, esc, panel}) {
    const title = `Update to ${asked.release}?`;
    if (panel) {
      const choice = await ask({title, sub: `${esc(asked.running.join(", "))}<br>Changes: ${esc(asked.changes.join(" · "))}`, buttons: [
        {label: "Cancel", value: "cancel"}, {label: `Update, finish on ${asked.from}`, value: "finish", primary: true},
        {label: "Update and stop " + them(asked.running), value: "stop", danger: true}]});
      return choice === "finish" || choice === "stop" ? choice : null;
    }
    const shown = ask({title, body: '<div id="ujobsBody"></div>', focus: "cancel",
      buttons: [{label: "Cancel", value: "cancel"}, {label: "Update", value: "update", primary: true}]});
    const body = document.getElementById("ujobsBody");
    draw(body, asked);
    return await shown === "update" ? body.querySelector('input[name="ujobs"]:checked').value : null;
  }

  // The automatic update waited for jobs and none runs now (bin/jobwait.py): Update installs at once
  const nothingRuns = u => !!(u.autoWait && u.autoWait.jobs && !u.autoWait.jobs.length);

  // The Update button's hover while the automatic update waits (update.json's autoWait): for the running jobs, or why;
  // when(iso) says a time as the page does
  function waitLine(u, when) {
    const w = u.autoWait;
    if (!w) return "";
    if (nothingRuns(u)) return "Nothing it waited for runs now: it installs by itself, or press Update";
    return w.jobs ? `Changes the review machinery; installs by itself when ${w.jobs.join(", ")} ${w.jobs.length === 1 ? "ends" : "end"}, `
      + "or press Update to install now (the running review finishes on the old version's files)"
      : `Not installed by itself: ${w.why} · next try ${when(w.next)}`;
  }

  // Whether the header shows Update: not while an update installs; with auto-update on, only when it cannot install
  // by itself (it waits on a job, local changes or a diverged copy block it, or its last try failed)
  const buttonShows = u => u.behind > 0 && !u.installing && (!u.autoUpdate || !!u.autoWait
    || !!(u.dirty && u.dirty.length) || u.ahead > 0 || !!(u.autoResult && !u.autoResult.ok));

  const asked = (running, changes = ["review machinery (bin/, skills/)", "app"]) => ({release: "v1.57.0", from: "v1.56.1", changes, running});
  return Object.assign(part("updatejobs", {draw, frame: "panel ujobs-frame", states: {
    "one review": asked(["api #212 · step 4/6 Find"]),
    "two jobs": asked(["api #212 · step 4/6 Find", "web #77 · private review"], ["review machinery (bin/, skills/)"]),
    "by hand": asked(["by hand · review run by hand"]),
  }}), {choose, waitLine, nothingRuns, buttonShows});
})();
