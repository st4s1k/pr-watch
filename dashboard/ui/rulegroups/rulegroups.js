// ---------- Settings → Repos & rules, Groups: a name for a list of authors, used in any rule. One line per group: its
// name, its members as one muted line, Edit, a red Remove (an × read as closing Edit); Edit opens its member list under it (each login with ×, and "+ add a
// GitHub login" with the logins on the page in its list, ui/dropdown/: a pick adds one) and reads Done. As
// specs/rules-accepted.png, column B (mockups/rules). of(): a group as Save sends it. prs(): the PRs on the page
// ({author, authorName}). esc: common.js; textWidth: ui/textwidth/ ----------
const ruleGroups = (() => {
  const split = text => String(text || "").split(/[\s,]+/).map(x => x.trim().replace(/^@/, "")).filter(Boolean);   // "@mia" is mia

  function member(login, prs) {                         // one author: the login (the name on hover) and ×
    const name = (prs().find(p => p.author === login && p.authorName) || {}).authorName;
    return `<li tabindex="0" data-login="${esc(login)}"${name ? ` title="${esc(name)}"` : ""}><span>${esc(login)}</span>`
      + `<button type="button" class="rr-x" data-unmember title="Remove ${esc(login)}" aria-label="Remove ${esc(login)}">×</button></li>`;
  }
  function summary(logins) { return logins.join(", "); }

  // one group; open: its member list shown (a new group, or one Save found a problem with)
  function line(name, logins, told, prs, open) {
    return `<div class="gline${open ? " open" : ""}"${told ? ` data-told="${esc(told)}"` : ""}>`
      + `<input type="text" class="gname" data-g="name" value="${esc(name)}" placeholder="Group name" aria-label="Group name">`
      + `<span class="gwho">${esc(open ? `${logins.length} ${logins.length === 1 ? "person" : "people"}` : summary(logins))}</span>`
      + `<button type="button" class="linkbtn" data-g="edit" aria-expanded="${open ? "true" : "false"}">${open ? "Done" : "Edit"}</button>`
      + `<button type="button" class="linkbtn danger" data-drop title="Remove this group" aria-label="Remove this group">Remove</button>`
      + `<div class="gedit"${open ? "" : " hidden"}><ul class="members" aria-label="Its GitHub logins">${logins.map(l => member(l, prs)).join("")}</ul>`
      + `<input type="text" class="gadd" data-g="add" placeholder="+ add a GitHub login" aria-label="Add a GitHub login to this group"${dropdown.typed("memberAuthors")}></div></div>`;
  }

  function field(groups, errors, prs) {
    return `<div class="rr-head gh"><div class="rr-title">Groups</div><div class="rr-help">A name for a list of authors, used in any rule.</div></div>`
      + `<div class="glist" id="groupRows">${Object.entries(groups).map(([name, logins]) => line(name, logins || [], errors["groups." + name], prs, !!errors["groups." + name])).join("")}</div>`
      + `<button type="button" class="rr-add" id="addGroup">+ Add group</button>`;
  }

  // a group as Save sends it: [name, logins], the list then what is typed and not yet added, each login once
  function of(row) {
    const logins = [];
    [...row.querySelectorAll(".members li")].map(li => li.dataset.login).concat(split(row.querySelector('[data-g="add"]').value))
      .forEach(login => { if (!logins.some(l => l.toLowerCase() === login.toLowerCase())) logins.push(login); });
    return [row.querySelector('[data-g="name"]').value.trim(), logins];
  }
  const blank = ([name, logins]) => !name && !logins.length;

  function read(root = document) {                      // {name: logins} as Save sends them; a blank line left out
    const groups = {};
    root.querySelectorAll("#groupRows .gline").forEach(row => { const group = of(row); if (!blank(group)) groups[group[0]] = group[1]; });
    return groups;
  }

  // the names' column (--gname): as wide as the longest name, or "Group name" on a blank one, measured from the text
  // (a width wins over field-sizing, and the app's WebKit may lack it); the CSS keeps it 70 px to a third of the row
  function fit(rows) {
    const names = [...rows.querySelectorAll(".gname")];
    if (!names.length) return;
    rows.style.setProperty("--gname", `${textWidth(names[0], names.map(n => n.value || n.placeholder)) + 2}px`);
  }
  const fitted = rows => { fit(rows); void document.fonts.ready.then(() => fit(rows)); };   // again once the fonts are in
  const titleIfCut = name => { name.title = name.scrollWidth > name.clientWidth ? name.value : ""; };   // on hover

  function toggle(row, open) {
    row.classList.toggle("open", open);
    row.querySelector(".gedit").hidden = !open;
    const edit = row.querySelector('[data-g="edit"]');
    edit.textContent = open ? "Done" : "Edit"; edit.setAttribute("aria-expanded", String(open));
    const logins = of(row)[1];
    row.querySelector(".gwho").textContent = open ? `${logins.length} ${logins.length === 1 ? "person" : "people"}` : summary(logins);
  }

  // the list's buttons and keys (once on root); edited(): after any change of a group
  function wire(root, prs, edited) {
    const add = row => {                                // Enter: the typed logins (a paste with commas or spaces: several)
      const box = row.querySelector('[data-g="add"]'), list = row.querySelector(".members");
      const have = new Set([...list.children].map(li => li.dataset.login.toLowerCase()));
      split(box.value).forEach(login => { if (!have.has(login.toLowerCase())) { have.add(login.toLowerCase()); list.insertAdjacentHTML("beforeend", member(login, prs)); } });
      box.value = ""; toggle(row, true); edited();
    };
    const drop = li => {                                // the focus moves to the next login
      const row = li.closest(".gline"), next = li.nextElementSibling || li.previousElementSibling;
      li.remove(); (next || row.querySelector('[data-g="add"]')).focus(); toggle(row, true); edited();
    };
    const rows = root.querySelector("#groupRows"), nameInput = '#groupRows [data-g="name"]';
    root.addEventListener("click", e => {
      const row = e.target.closest(".gline");
      if (e.target.closest("#addGroup")) {
        rows.insertAdjacentHTML("beforeend", line("", [], "", prs, true));
        fit(rows); rows.lastElementChild.querySelector(".gname").focus(); edited();
      } else if (row && e.target.closest('[data-g="edit"]')) toggle(row, !row.classList.contains("open"));
      else if (row && e.target.closest("[data-unmember]")) drop(e.target.closest("li"));
      else if (row && e.target.closest("[data-drop]")) { row.remove(); fit(rows); edited(); }
    });
    root.addEventListener("input", e => { if (e.target.matches(nameInput)) fit(rows); });   // a rename, as you type
    root.addEventListener("pick", e => { if (e.target.matches('#groupRows [data-g="add"]')) add(e.target.closest(".gline")); });   // a login from the list
    root.addEventListener("mouseover", e => { if (e.target.matches(nameInput)) titleIfCut(e.target); });
    fitted(rows);
    root.addEventListener("keydown", e => {
      if (e.target.matches('#groupRows [data-g="add"]') && e.key === "Enter" && !e.isComposing) { e.preventDefault(); e.stopPropagation(); add(e.target.closest(".gline")); }
      else if (e.target.matches("#groupRows .members li") && (e.key === "Delete" || e.key === "Backspace")) { e.preventDefault(); drop(e.target); }
    });
  }

  const PRS = () => [];
  const draw = (el, {groups, open}) => {
    el.innerHTML = field(groups, open ? {["groups." + open]: ""} : {}, PRS); fitted(el.querySelector("#groupRows"));   // the gallery adds el after
    if (open) toggle(el.querySelector(".gline:last-child"), true);
  };
  return Object.assign(part("rulegroups", {draw, frame: "panel", states: {
    "one line each, the second open": {groups: {dotnet: ["ana-lee", "dan-moss", "dora-ivy", "mia-kos"],
      mobile: ["bo-reid", "bea-ross", "cy-lane", "eli-park", "fay-wu"]}, open: "mobile"},
    "the longest name sets the column": {groups: {"backend-dotnet": ["ana-lee", "dan-moss"], qa: ["bo-reid"]}, open: "qa"},
  }}), {field, of, blank, read, wire});
})();
