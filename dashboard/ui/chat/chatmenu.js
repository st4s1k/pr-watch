// ---------- chatmenu: the right-click menu of a chat message (ui/chat/) ----------
// On a message with nothing selected: Copy message, Quote message (the session's only), Select message. On words
// selected inside one message: Copy (⌘C) and Quote, of just those words. grab(e) takes the selection on the mouse
// down, since WebKit selects the word under the cursor before the menu asks; place(e, m, picked) opens the menu at
// the cursor, inside the chat; hold(e, open) opens it on a long press (a phone has no right click); Menu closes on
// Escape (it alone takes the key), a click outside, or a press. Its look is the app's ⋯ menu
// (ui/cardbar's .tkmenu .cbmenu).
const chatMenu = (() => {
  const {html, useEffect, useRef} = htmPreact;
  const WIDE = 200, HIGH = 120;                         // px the menu may take: kept inside the chat
  const HOLD = 500;                                     // ms a finger stays down for the menu
  let timer = 0;
  const words = el => {                                 // the words selected inside this bubble
    const sel = getSelection();
    return sel.anchorNode && el.contains(sel.anchorNode) && el.contains(sel.focusNode) ? sel.toString() : "";
  };
  const grab = e => e.button === 2 || e.ctrlKey ? words(e.currentTarget) : "";   // on the mouse down of a right click
  const hold = (e, open) => {                           // a finger down: open(a click-like event) after HOLD ms
    const {clientX, clientY} = e.touches[0], el = e.currentTarget;
    clearTimeout(timer);
    timer = setTimeout(() => open({currentTarget: el, clientX, clientY, preventDefault() {}}), HOLD);
  };
  const release = () => clearTimeout(timer);
  const place = (e, m, picked) => {
    e.preventDefault();
    if (!picked) getSelection().removeAllRanges();
    const box = e.currentTarget.closest(".cht").getBoundingClientRect();
    return {x: Math.max(0, Math.min(e.clientX - box.left, box.width - WIDE)), y: Math.max(0, Math.min(e.clientY - box.top, box.height - HIGH)),
      m, picked, el: e.currentTarget};
  };
  const select = el => {
    const range = document.createRange();
    range.selectNodeContents(el.querySelector(".cht-text"));
    getSelection().removeAllRanges(); getSelection().addRange(range);
  };
  const Menu = ({at, onQuote, onClose}) => {
    const ref = useRef(null);
    useEffect(() => {
      const key = e => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); onClose(); } };   // before the page's own Escape
      const away = e => { if (ref.current && !ref.current.contains(e.target)) onClose(); };
      document.addEventListener("keydown", key, true); document.addEventListener("mousedown", away);
      return () => { document.removeEventListener("keydown", key, true); document.removeEventListener("mousedown", away); };
    }, []);
    const copy = words => { navigator.clipboard.writeText(words).catch(() => {}); };
    const items = at.picked
      ? [["Copy", () => copy(at.picked), "⌘C"], ["Quote", () => onQuote(at.picked)]]
      : [["Copy message", () => copy(at.m.text)], ...(at.m.who === "session" ? [["Quote message", () => onQuote(at.m.text)]] : []), ["Select message", () => select(at.el)]];
    return html`<div class="tkmenu cht-ctx" ref=${ref} style=${{left: at.x + "px", top: at.y + "px"}}><div class="cbmenu" role="menu">
      ${items.map(([label, run, key]) => html`<button role="menuitem" onClick=${() => { run(); onClose(); }}>${label}${key ? html`<span class="cht-key">${key}</span>` : ""}</button>`)}</div></div>`;
  };
  return {grab, words, hold, release, place, Menu};
})();
