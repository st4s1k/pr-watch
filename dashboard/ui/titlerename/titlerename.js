// ---------- the header's title renames in place ----------
// The maintainer, 2026-11-06: "double click from main page on the title should make it an input, editable with an
// underline, but keep the font style and size as it was when not editable, out would be like a preview before hitting
// enter and saving". A double-click turns the title into a field with the title's own look (titlerename.css adds the
// solid underline of the typed fields), so what you type is the title as you see it. Enter saves, Escape puts the
// old title back, and a click away saves, as Finder's rename does ("no keep it as in finder"). An empty title or the
// same one saves nothing. The save is Settings' own for the Title setting (POST /settings/general/save), so Undo last
// save lists it. mount(h1, {saved, toast}): saved(title) after a save lands.
const titleRename = (() => {
  const SAVE = "/settings/general/save";
  const HOVER = "Double-click to rename";

  // the save, through the form post Settings sends; true when the section took it (a refused one shows its problems)
  async function save(title) {
    const html = await api.form(SAVE, {title});
    return html !== "" && !/class="problems"[^>]*role="alert">\s*[^\s<]/.test(html);
  }

  function mount(h1, {saved, toast}) {
    h1.title = HOVER;
    h1.addEventListener("dblclick", () => {
      if (h1.classList.contains("renaming")) return;
      const old = h1.textContent, field = document.createElement("input");
      let done = false;                                  // Enter, Escape or the blur already ended this edit
      field.type = "text"; field.className = "titlein"; field.value = old; field.spellcheck = false;
      field.setAttribute("aria-label", "Title");
      const fit = () => { field.size = Math.max(field.value.length, 4); };   // where field-sizing is unknown
      const close = title => { done = true; h1.classList.remove("renaming"); h1.title = HOVER; h1.textContent = title; };
      const finish = async keep => {
        if (done) return;
        const title = field.value.trim();
        if (!keep || !title || title === old) return close(old);
        close(title);                                    // the new title shows while the save is on its way
        let ok = false;
        try { ok = await save(title); } catch (e) { ok = false; }
        if (ok) saved(title);
        else { h1.textContent = old; toast("The title was not saved", true); }
      };
      field.addEventListener("input", fit);
      field.addEventListener("keydown", e => {
        if (e.key === "Enter") { e.preventDefault(); void finish(true); }
        else if (e.key === "Escape") { e.preventDefault(); void finish(false); }
      });
      field.addEventListener("blur", () => finish(true));
      h1.classList.add("renaming"); h1.removeAttribute("title");
      h1.textContent = ""; h1.append(field); fit();
      field.focus(); field.select();
    });
  }

  return {mount};
})();
