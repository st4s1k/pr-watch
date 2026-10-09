// ---------- a word that is a dropdown (Settings → Rules: a rule reads as a sentence, its words are its dropdowns):
// the word with a dotted underline, no box. A native select lies over the word, unseen, so the menu, the keyboard and
// the screen reader are the system's own (Tab reaches the word, Space opens it); the word shows the choice. An empty
// value reads muted ("default (manual)"), or muted and italic ("any repo"). text(): the same look for a word you type
// (a login or a group), its width following what it holds. esc: common.js; textWidth: ui/textwidth/ ----------
const wordPick = (() => {
  // choices: [[value, label, word?]]: word, what the sentence shows for it where that is not its label in the menu
  // ("only when you ask" for "Only when you ask"); empty: the look of the value "" ("dflt" muted, "any" muted and
  // italic); none: the word for "" when its option's label is longer ("any repo" for "Any repo"); attrs: more of the
  // select's attributes
  function select({q, value, choices, label, empty = "dflt", none = "", attrs = ""}) {
    const now = choices.find(([v]) => v === value) || choices[0] || ["", ""];   // none yet: another part draws them
    return `<span class="wp${now[0] === "" ? " " + empty : ""}" data-empty="${empty}"${none ? ` data-none="${esc(none)}"` : ""}>`
      + `<span class="wp-w" aria-hidden="true">${esc(now[0] === "" && none ? none : now[2] || now[1])}</span>`
      + `<select ${q ? `data-q="${esc(q)}" ` : ""}aria-label="${esc(label)}"${attrs}>`
      + choices.map(([v, name, word]) => `<option value="${esc(v)}"${word ? ` data-word="${esc(word)}"` : ""}${v === now[0] ? " selected" : ""}>${esc(name)}</option>`).join("")
      + `</select></span>`;
  }

  // a typed word: placeholder its muted, italic word when empty ("anyone"); list: the id of its datalist, taken only
  // while it is focused (its arrow takes room). An unseen copy of its text gives the word its width; the field lies over it
  function text({q, value, placeholder, label, list}) {
    return `<span class="wp wp-t" data-empty="any"><span class="wp-w" aria-hidden="true">${esc(value || placeholder)}</span>`
      + `<input type="text" data-q="${esc(q)}" value="${esc(value || "")}" placeholder="${esc(placeholder)}" aria-label="${esc(label)}"`
      + ` data-list="${esc(list)}" autocomplete="off" spellcheck="false"></span>`;
  }
  // the app's WebKit draws a datalist as wide as its field: while the word is edited, its box is as wide as its widest
  // choice (--wp-open; the CSS caps it at the line); closed, the word's own width again
  document.addEventListener("focusin", e => {
    if (!e.target.matches(".wp-t > input")) return;
    const input = e.target, list = document.getElementById(input.dataset.list);
    input.setAttribute("list", input.dataset.list);
    input.parentNode.style.setProperty("--wp-open", `${textWidth(input, list ? [...list.options].flatMap(o => [o.value, o.label]) : [])}px`);
  });
  document.addEventListener("focusout", e => {
    if (!e.target.matches(".wp-t > input")) return;
    e.target.removeAttribute("list");
    e.target.parentNode.style.removeProperty("--wp-open");
  });

  // every word under root shows its control's value now (a pick, a list of choices drawn again, a typed word)
  function sync(root) {
    root.querySelectorAll(".wp").forEach(word => {
      const control = word.querySelector("select, input"), empty = control.value === "";
      if (control.tagName === "SELECT") {
        const chosen = control.selectedOptions[0];
        word.querySelector(".wp-w").textContent = empty && word.dataset.none ? word.dataset.none : chosen ? chosen.dataset.word || chosen.text : "";
      } else word.querySelector(".wp-w").textContent = control.value || control.placeholder;
      word.classList.toggle(word.dataset.empty, empty);
      word.classList.toggle("off", control.disabled);
    });
  }

  const LEVELS = [["", "default (Full review)"], ["full", "Full review"], ["comments", "Comments only"], ["none", "Not reviewed"]];
  const draw = (el, {value, typed}) => {
    el.innerHTML = `<span class="rr-s">PRs by ${text({q: "who", value: typed, placeholder: "anyone", label: "Author", list: ""})} get `
      + `${select({q: "review_level", value, choices: LEVELS, label: "What a review may do"})}</span>`;
    sync(el);
  };
  return Object.assign(part("wordpick", {draw, frame: "panel", states: {
    "closed": {value: "comments", typed: "dotnet"},
    "default (…) muted": {value: "", typed: "dotnet"},
    "anyone, muted and italic": {value: "none", typed: ""},
  }}), {select, text, sync});
})();
