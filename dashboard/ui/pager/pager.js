// ---------- a list's pages: ‹ 1 … 4 5 6 … 16 › (look A, mockups/redesign-rows: .pager) ----------
// Recent's on its heading, Activity's over its list, Sessions' under its rows. Pager: the nav with its buttons;
// into(nav, props): the buttons drawn into a nav of the page, hidden when there is one page. props: {page, pages,
// onPage(n), attr (each button's page, "prev", "next" or its number, in this attribute: data-page)}. After a press,
// once the page changed, the keyboard stays on the same button, else on the page shown.
const pager = (() => {
  const {html, render, useRef, useLayoutEffect} = htmPreact;

  function Buttons({page, pages, onPage, attr = "data-page"}) {
    const nums = useRef(null), pressed = useRef(null);
    useLayoutEffect(() => {
      const press = pressed.current;
      if (!press || press.page === page) return;
      pressed.current = null;
      const nav = nums.current.parentElement, twin = nav.querySelector(`[${attr}="${press.key}"]`);
      (twin && !twin.disabled ? twin : nav.querySelector('[aria-current="page"]')).focus();
    }, [page]);
    const go = (key, to) => { pressed.current = {key, page}; onPage(to); };
    const end = (key, sign, label, off, to) => html`<button class="pv" key=${key} ...${{[attr]: key}} aria-label=${label}
      title=${label} disabled=${off} onClick=${() => go(key, to)}>${sign}</button>`;
    return [end("prev", "‹", "Previous page", page <= 1, page - 1),
      html`<span class="nums" key="nums" ref=${nums}>${pageNumbers(page, pages).map((n, i) => n === null
        ? html`<span class="gap" aria-hidden="true" key=${"gap" + i}>…</span>`
        : html`<button key=${n} ...${{[attr]: n}} aria-label=${`Page ${n} of ${pages}`}
            aria-current=${n === page ? "page" : undefined} onClick=${() => go(n, n)}>${n}</button>`)}</span>`,
      end("next", "›", "Next page", page >= pages, page + 1)];
  }
  const Pager = ({label, ...props}) => html`<nav class="pager" aria-label=${label}><${Buttons} ...${props}/></nav>`;

  function into(nav, props) {
    nav.hidden = props.pages <= 1;
    render(nav.hidden ? null : html`<${Buttons} ...${props}/>`, nav);
  }

  const draw = (el, props) => render(html`<${Pager} ...${props}/>`, el);
  const view = (page, pages) => ({page, pages, label: "Pages", onPage: () => {}});
  return Object.assign(part("pager", {kind: "bar", note: "A list's pages.", draw, frame: "panel pager-frame", states: {
    "first of 2": view(1, 2), "the middle of 16": view(6, 16), "the last of 3": view(3, 3),
  }}), {Pager, into});
})();
