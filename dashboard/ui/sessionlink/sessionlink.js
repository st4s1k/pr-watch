// ---------- sessionlink: every place that names a session draws it through this one part ----------
// link({id, name, words, ended}): a small screen icon and the session's name, optionally its live words ("running
// tests · 1 h"). A press opens the one viewer (ui/sessionview/) on its screen, view only. Look A of
// dev/mockups/session-view/. The part reads nothing: the page gives it the session's id, its name and its words.
const sessionLink = (() => {
  const {html} = htmPreact;
  const MARK = html`<svg class="slmk" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><rect x="1.8" y="2.8" width="12.4" height="10.4" rx="1.6"/><path d="M4.6 6.4 6.8 8.2 4.6 10M8.4 10.4h3"/></svg>`;

  const link = ({id, name, words = "", ended = false}) =>
    html`<button type="button" class=${"seslink" + (ended ? " ended" : "")} data-session-view=${id} title="See its screen, view only">${MARK}<span class="slname">${name}</span>${words && html`<span class="sllive"> · ${words}</span>`}</button>`;

  return {link};
})();
