// ---------- a word that is a dropdown (Settings → Rules: a rule reads as a sentence, its words are its dropdowns):
// the word with a dotted underline, no box. The word is a button that opens our own list under it (ui/dropdown/), so
// the list is as wide as its widest choice, never the system's (Tab reaches the word, Space opens it); its value is
// the choice in force and the word shows it. An empty value reads muted ("default (manual)"), or muted and italic
// ("any repo"). text(): the same look for a word you type (a login or a group), its width following what it holds
// up to its line, the same list under it. esc: common.js ----------
const wordPick = (() => {
  // choices: [[value, label, word?]]: word, what the sentence shows for it where that is not its label in the list
  // ("only when you ask" for "Only when you ask"); empty: the look of the value "" ("dflt" muted, "any" muted and
  // italic); none: the word for "" when its choice's label is longer ("any repo" for "Any repo"); attrs: more of the
  // word's attributes
  function select({q, value, choices, label, empty = "dflt", none = "", attrs = ""}) {
    const list = choices.map(([v, name, word]) => Object.assign({value: v, label: name}, word ? {word} : {}));
    const now = list.find(c => c.value === value) || list[0] || {value: "", label: ""};   // none yet: another part draws them
    return `<span class="wp${now.value === "" ? " " + empty : ""}" data-empty="${empty}"${none ? ` data-none="${esc(none)}"` : ""}>`
      + `<button type="button" class="wp-w" ${q ? `data-q="${esc(q)}" ` : ""}value="${esc(now.value)}" aria-label="${esc(label)}"`
      + `${dropdown.picker(list)}${attrs}>${esc(now.value === "" && none ? none : now.word || now.label)}</button></span>`;
  }

  // a typed word: placeholder its muted, italic word when empty ("anyone"); list: the name of its choices
  // (dropdown.list()). An unseen copy of its text gives the word its width, up to its line; the field lies over it
  function text({q, value, placeholder, label, list}) {
    return `<span class="wp wp-t" data-empty="any"><span class="wp-w" aria-hidden="true">${esc(value || placeholder)}</span>`
      + `<input type="text" data-q="${esc(q)}" value="${esc(value || "")}" placeholder="${esc(placeholder)}" aria-label="${esc(label)}"`
      + `${dropdown.typed(list)} spellcheck="false"></span>`;
  }

  // every word under root shows its control's value now (a pick, a list of choices drawn again, a typed word)
  function sync(root) {
    root.querySelectorAll(".wp").forEach(word => {
      const control = word.querySelector("[data-dd], input"), empty = control.value === "";
      if (control.matches("[data-dd]")) {
        const chosen = dropdown.chosen(control);
        control.textContent = empty && word.dataset.none ? word.dataset.none : chosen ? chosen.word || chosen.label : "";
      } else word.querySelector(".wp-w").textContent = control.value || control.placeholder;
      word.classList.toggle(word.dataset.empty, empty);
      word.classList.toggle("off", control.disabled);
    });
  }

  const LEVELS = [["", "default (Full review)"], ["full", "Full review"], ["comments", "Comments only"], ["none", "Not reviewed"]];
  const draw = (el, {value, typed, hover}) => {
    el.innerHTML = `<span class="rr-s">PRs by ${text({q: "who", value: typed, placeholder: "anyone", label: "Author", list: ""})} get `
      + `${select({q: "review_level", value, choices: LEVELS, label: "What a review may do"})}</span>`;
    sync(el);
    if (hover) showHover(el, "button.wp-w");
  };
  return Object.assign(part("wordpick", {kind: "menu", note: "A word in a rule that opens its own list.",
    lacks: {disabled: "None. Not checked.", busy: "None. Not checked.", error: "None. Not checked."},
    draw, frame: "panel", states: {
    normal: {value: "comments", typed: "dotnet"},
    hover: {value: "comments", typed: "dotnet", hover: true},
    "default (…) muted": {value: "", typed: "dotnet"},
    "anyone, muted and italic": {value: "none", typed: ""},
  }}), {select, text, sync});
})();
