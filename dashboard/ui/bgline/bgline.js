// ---------- the header's word on the background reviews: they run, none starts, or which PR's start fails ----------
// None starts (failing: not logged in, tmux): a link to the setup if it fixes that (failing.setupFixes), else to Errors. A
// PR whose own start fails (held: {"web#77": {why, since}}, bin/startfail.py): "Review can't start: web #77", why in
// the hover; the others start. null while the watcher starts no sessions itself: the header says who watches. v: the
// page's when and setup address. why(): the same for a queued PR's card.
const bgLine = (() => {
  const named = key => key.replace("#", " #");          // "web#77": "web #77"
  const line = (bg, v) => {
    if (!bg.active) return null;
    if (bg.failing) return {
      html: `<a href="${bg.failing.setupFixes ? v.setup : "#errors"}">Background reviews not starting</a>`,
      title: `${bg.failing.why} (since ${v.when(bg.failing.since)}). The PRs wait and are tried again at each check; ${
        bg.failing.setupFixes ? "Re-run setup (Check) shows what is missing" : "Errors says what to do"}`};
    const held = Object.keys(bg.held || {}).sort((a, b) => Number(a > b) - Number(a < b)), more = held.length > 1;
    if (held.length) return {text: `${more ? "Reviews" : "Review"} can't start: ${held.map(named).join(", ")}`,
      title: held.map(key => `${named(key)}: ${bg.held[key].why} (since ${v.when(bg.held[key].since)})`).join("\n")
        + `\n${more ? "These PRs wait and are" : "This PR waits and is"} tried again at each check; the others start`};
    return {text: "Reviews run in the background",
      title: "The watcher starts a Claude Code session in tmux for each PR to review, one at a time (tmux -L pr-watch ls lists them)"};
  };
  // a queued PR's card: why its review can't start, its own start's or, while none runs, every PR's; else undefined
  const why = (bg, pr, running) => ((bg.held || {})[`${pr.repo}#${pr.number}`] || (!running && bg.failing) || {}).why;
  return {line, why};
})();
