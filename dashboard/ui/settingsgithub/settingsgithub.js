// ---------- Settings → GitHub: the Check GitHub access field, and the bar's "Saved at" note ----------
// The page draws field(helpHtml) at the end of the GitHub section (its button is sent by the form's delegated click: index.html,
// sendConfig(true)); after a save it writes saved(note, "HH:MM", applied) in the bar, where it stays until the next change.
const settingsGithub = (() => {
  function field(helpHtml) {
    return `<div class="field" id="checkField"><span class="name">GitHub access</span><div>`
      + `<button type="button" id="cfgCheck" title="Can each watched repo and your login be read from GitHub? Saves nothing.">Check GitHub access</button> `
      + `<span class="note" id="cfgCheckNote" aria-live="polite"></span></div>`
      + `<div class="help">${helpHtml("Reads each repo of the form and your login from GitHub, as Save does. Saves nothing.")}</div></div>`;
  }

  function saved(note, hhmm, applied) {
    note.textContent = ["Saved at " + hhmm, ...(applied || [])].join(" · ");
    note.title = note.textContent;                      // the bar cuts a long line with …: the hover has it whole
    note.dataset.saved = "1";
  }

  function forget(note) {                               // the next change: the words go, the mark with them
    if (!note.dataset.saved) return;
    note.textContent = note.title = "";
    delete note.dataset.saved;
  }

  return {field, saved, forget};
})();
