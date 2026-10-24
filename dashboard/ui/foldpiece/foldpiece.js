// ---------- One fold piece: the title bar, the content after the chevron, one open and close for all ----------
// The maintainer, 2026-10-24: "chevrons usually have titlebars as well that close it", "One fold component". The wrapper
// and the bar are always the same elements and only the body comes and goes, so a redraw never turns the bar into
// another element under a click. The chevron and the whole bar toggle; a link, button, field or menu on the bar does
// its own thing. Enter or Space on the bar toggles. Its look: ui/foldpiece/foldpiece.css.
// Fold({open, onToggle, bar, barProps, cls, bodyCls, children}): bar: what the title bar shows after the chevron;
// barProps: its class and data-*; cls: the wrapper's class while it is open; bodyCls: the body's (the one box .fpin
// inside it holds the children, so the line runs to their end); children: the body. inside(event): a press of its own, never the bar's. keyed(flip): the
// key handler of a row that toggles by hand.
const foldPiece = (() => {
  const {html} = htmPreact;
  const inside = event => event.target.closest("a, button, input, label, select, .tkmenu");
  const keyed = flip => event => {
    if ((event.key === "Enter" || event.key === " ") && event.target === event.currentTarget) { event.preventDefault(); flip(); }
  };
  const Fold = ({open, onToggle, bar, barProps = {}, cls = "", bodyCls = "", children}) => html`<div class=${"fp" + (open ? " on " + cls : "")}>
    <div ...${barProps} class=${"fpbar " + (barProps.class || "")} role="button" tabIndex="0" aria-expanded=${open ? "true" : "false"}
      onClick=${event => { if (!inside(event)) onToggle(); }} onKeyDown=${keyed(onToggle)}>
      <span class=${caretUi.cls(open)} aria-hidden="true"></span>${bar}</div>
    ${open && html`<div class=${"fpbody " + bodyCls}><div class="fpin">${children}</div></div>`}</div>`;
  return {Fold, inside, keyed};
})();
