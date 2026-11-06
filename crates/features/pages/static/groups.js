// Settings › Repos & rules › Groups as the old page drew them (ui/rulegroups/): one line for each group, its name, its
// members as one muted line, Edit and a red Remove. Edit opens its members, each with ×, and "+ add a GitHub login" with
// the logins on the page in its list; it reads Done. The form still sends one text, `name: login, login` a line, kept in
// a hidden field: every edit rewrites it and sends change.
(() => {
  const rows = document.getElementById("groupRows");
  const hidden = document.querySelector('input[type=hidden][name="groups"]');
  if (!rows || !hidden) return;
  const split = (text) => String(text || "").split(/[\s,]+/).map((x) => x.trim().replace(/^@/, "")).filter(Boolean);
  const people = (row) => [...row.querySelectorAll(".members li")].map((li) => li.dataset.login);
  const named = (n) => `${n} ${n === 1 ? "person" : "people"}`;

  const member = (login) => {
    const li = document.createElement("li");
    li.tabIndex = 0;
    li.dataset.login = login;
    const name = document.createElement("span");
    name.textContent = login;
    const x = Object.assign(document.createElement("button"), { type: "button", className: "xmark", title: `Remove ${login}` });
    x.dataset.unmember = "";
    x.setAttribute("aria-label", `Remove ${login}`);
    li.append(name, x);
    return li;
  };
  const blank = () => {
    const row = document.createElement("div");
    row.className = "gline";
    row.innerHTML = '<input type="text" class="gname" data-g="name" placeholder="Group name" aria-label="Group name"><span class="gwho"></span>'
      + '<button type="button" class="linkbtn" data-g="edit" aria-expanded="false">Edit</button>'
      + '<button type="button" class="linkbtn danger" data-drop title="Remove this group" aria-label="Remove this group">Remove</button>'
      + '<div class="gedit" hidden><ul class="members" aria-label="Its GitHub logins"></ul>'
      + '<input type="text" class="gadd" data-g="add" data-list="member-logins" placeholder="+ add a GitHub login" aria-label="Add a GitHub login to this group" autocomplete="off"></div>';
    return row;
  };

  // the one text the form sends: a group a line, the typed name, its people and what is typed and not yet added; a blank line left out
  const text = () => [...rows.querySelectorAll(".gline")].map((row) => {
    const logins = [...new Set(people(row).concat(split(row.querySelector('[data-g="add"]').value)))];
    return [row.querySelector('[data-g="name"]').value.trim(), logins];
  }).filter(([name, logins]) => name || logins.length).map(([name, logins]) => `${name}: ${logins.join(", ")}`).join("\n");
  const sync = () => { hidden.value = text(); hidden.dispatchEvent(new Event("change", { bubbles: true })); };

  const toggle = (row, open) => {
    row.classList.toggle("open", open);
    row.querySelector(".gedit").hidden = !open;
    const edit = row.querySelector('[data-g="edit"]');
    edit.textContent = open ? "Done" : "Edit";
    edit.setAttribute("aria-expanded", String(open));
    const list = people(row);
    row.querySelector(".gwho").textContent = open ? named(list.length) : list.join(", ");
  };
  const add = (row) => {
    const box = row.querySelector('[data-g="add"]'), have = new Set(people(row).map((l) => l.toLowerCase()));
    split(box.value).forEach((login) => { if (!have.has(login.toLowerCase())) { have.add(login.toLowerCase()); row.querySelector(".members").append(member(login)); } });
    box.value = "";
    toggle(row, true);
    sync();
  };

  document.addEventListener("click", (e) => {
    const row = e.target.closest?.("#groupRows .gline");
    if (e.target.closest?.("#addGroup")) {
      const fresh = blank();
      rows.append(fresh);
      toggle(fresh, true);
      fresh.querySelector(".gname").focus();
      sync();
    } else if (row && e.target.closest('[data-g="edit"]')) toggle(row, !row.classList.contains("open"));
    else if (row && e.target.closest("[data-unmember]")) {
      const li = e.target.closest("li"), next = li.nextElementSibling || li.previousElementSibling;
      li.remove();
      (next || row.querySelector('[data-g="add"]')).focus();
      toggle(row, true);
      sync();
    } else if (row && e.target.closest("[data-drop]")) { row.remove(); sync(); }
  });
  document.addEventListener("input", (e) => { if (e.target.matches?.('#groupRows [data-g="name"]')) sync(); });
  document.addEventListener("pick", (e) => { if (e.target.matches?.('#groupRows [data-g="add"]')) add(e.target.closest(".gline")); });
  document.addEventListener("keydown", (e) => {
    if (e.target.matches?.('#groupRows [data-g="add"]') && e.key === "Enter" && !e.isComposing && !e.defaultPrevented) { e.preventDefault(); add(e.target.closest(".gline")); }
    else if (e.target.matches?.("#groupRows .members li") && (e.key === "Delete" || e.key === "Backspace")) { e.preventDefault(); e.target.querySelector("[data-unmember]").click(); }
  });
})();
