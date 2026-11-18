// ---------- sessionlink: every place that names a session draws it through this one part ----------
// link({id, name, words, ended}): a small screen icon and the session's name, optionally its live words ("running
// tests · 1 h"). A press opens the one viewer (ui/sessionview/) on its screen, view only. Look A of
// ~/.pr-watch-dev/mockups/session-view/. The part reads nothing: the page gives it the session's id, its name and its words.
// link() is for Preact; text() is the same markup as a string, for the places that draw HTML (never inside a button,
// an anchor or a title: a link cannot nest there).
const sessionLink = (() => {
  const {html, render} = htmPreact;
  const TITLE = "See its screen, view only";
  const MARK = {attrs: {class: "slmk", viewBox: "0 0 16 16", fill: "none", stroke: "currentColor", "stroke-width": "1.6", "aria-hidden": "true"},
    inner: '<rect x="1.8" y="2.8" width="12.4" height="10.4" rx="1.6"/><path d="M4.6 6.4 6.8 8.2 4.6 10M8.4 10.4h3"/>'};
  const SVG_ATTRS = Object.entries(MARK.attrs).map(([name, value]) => ` ${name}="${value}"`).join("");   // constants: nothing to escape
  const klass = ended => "seslink" + (ended ? " ended" : "");

  const link = ({id, name, words = "", ended = false}) =>
    html`<button type="button" class=${klass(ended)} data-session-view=${id} title=${TITLE}><svg ...${MARK.attrs} dangerouslySetInnerHTML=${{__html: MARK.inner}}/><span class="slname">${name}</span>${words && html`<span class="sllive"> · ${words}</span>`}</button>`;

  const text = ({id, name, words = "", ended = false}) =>
    `<button type="button" class="${klass(ended)}" data-session-view="${esc(id)}" title="${TITLE}"><svg${SVG_ATTRS}>${MARK.inner}</svg><span class="slname">${
      esc(name)}</span>${words ? `<span class="sllive"> · ${esc(words)}</span>` : ""}</button>`;

  const draw = (el, props) => render(html`<${link} ...${props}/>`, el);
  const states = {
    "a name": {id: "ABC-123-api-195-fix", name: "ABC-123-api-195-fix"},
    "with its live words": {id: "ABC-123-api-195-fix", name: "ABC-123-api-195-fix", words: "running tests · 1 h"},
    ended: {id: "ABC-123-api-195-fix", name: "ABC-123-api-195-fix", ended: true},
  };
  return Object.assign(part("sessionlink", {kind: "other", note: "A session's name as a link.", draw, frame: "panel", states}), {link, text});
})();
