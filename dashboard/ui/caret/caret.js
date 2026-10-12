// ---------- One caret for every fold: a chevron before its words, › folded, turned down open ----------
// The maintainer, 2026-10-12, picked column A of mockups/carets ("carret lgtm"): every fold the same caret, 14 px in an
// 18 px column before its words. Its look, and a <details>' own caret: ui/caret/caret.css. html(open):
// the caret, for a fold drawn as HTML (a band's heading, a PR's row); cls(open): its class, for one drawn with htm
// (My tickets').
const caretUi = (() => {
  const cls = open => `fcaret${open ? " on" : ""}`;
  const html = open => `<span class="${cls(open)}" aria-hidden="true"></span>`;
  return {cls, html};
})();
