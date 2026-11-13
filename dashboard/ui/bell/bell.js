// ---------- the bell: Notifications on or off, a round button in the header between the theme button and Settings ----------
// A bell when on, a bell with a slash when off; a click switches at once (onToggle(on): the page saves it, as the switch
// did). The menu-bar panel keeps its own Notifications switch row.
const bellUi = (() => {
  const {html, render} = htmPreact;
  const BELL = "M4 7a4 4 0 0 1 8 0v3l1.2 2H2.8L4 10z";
  const icon = on => html`<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"
    stroke-linejoin="round" aria-hidden="true"><path d=${BELL}/><path d="M6.5 13.5a1.6 1.6 0 0 0 3 0"/>${on ? null : html`<path d="M2.5 2.5l11 11"/>`}</svg>`;
  const title = on => on ? "Notifications on: click to turn them off (a critical error always notifies)"
    : "Notifications off: click to turn them on";

  function Bell({on, onToggle}) {                       // on: notifications on; onToggle(on): the new state
    return html`<button class=${"gear bell" + (on ? " on" : "")} id="bellBtn" aria-label="Notifications" aria-pressed=${String(on)}
      title=${title(on)} onClick=${() => onToggle(!on)}>${icon(on)}</button>`;
  }

  const draw = (el, {on, onToggle = () => {}}) => render(html`<${Bell} on=${on} onToggle=${onToggle}/>`, el);

  function mount(el, onToggle) {                       // the store's "bell" slice ({on}) into el, from now on
    store.subscribe("bell", ({on}) => draw(el, {on, onToggle}));
  }

  return Object.assign(part("bell", {kind: "button", note: "The header's Notifications bell.",
    lacks: {hover: "None. Not checked.", disabled: "None. Not checked.", busy: "None. Not checked.", error: "None. Not checked."},
    draw, frame: "hright", states: {
    normal: {on: true},
    "off": {on: false},
  }}), {mount});
})();
