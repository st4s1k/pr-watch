// The small controls of Settings the old page had (ui/timefield/, pickmenu's clock field, jiramoves, reviewmodels):
// an interval as "a preset, or a number and a unit" that keeps seconds; a time of day as 24 h text that steps with the
// arrow keys (never a native time field: it shows AM or PM on a 12 h Mac); the Jira moves' statuses filled from the
// statuses read; a click on a row's value side focuses its field; the effort's Default following the row's model; a part that is live only while its switch is on.
(() => {
  const tell = (el) => el.dispatchEvent(new Event("prw:sync", { bubbles: true }));
  const near = (el, selector) => el.closest?.(selector);

  // ----- an interval: the seconds sit in the hidden input of the field, the form sends that
  const light = (field) => {
    const value = field.querySelector("input[type=hidden]").value, tpick = field.querySelector(".tpick");
    const preset = [...tpick.options].some((o) => o.value === value && o.value !== "other");
    tpick.querySelector("option[value=other]").hidden = preset;
    tpick.value = preset ? value : "other";
    tell(tpick);
  };
  const interval = (e) => {
    const field = near(e.target, ".timefield");
    if (!field || e.target.type === "hidden") return;
    const hidden = field.querySelector("input[type=hidden]"), number = field.querySelector(".tnum");
    const unit = field.querySelector(".tunit"), tpick = field.querySelector(".tpick");
    if (e.target === tpick) {                           // a preset: its seconds, the number emptied, back to min
      if (tpick.value === "other") return;
      hidden.value = tpick.value;
      number.value = "";
      number.removeAttribute("title");
      unit.value = "60";
      tell(unit);
    } else {
      const text = number.value.trim();
      if (e.target !== number && text === "" && !number.validity.badInput) return;   // a unit with no number: the preset stays
      number.removeAttribute("title");
      hidden.value = number.validity.badInput ? "?" : text === "" ? "" : String(Math.round(Number(text) * Number(unit.value)));
    }
    light(field);
  };
  ["input", "change"].forEach((type) => document.addEventListener(type, interval, true));

  // ----- a time of day: a click picks the hour or the minutes, ↑ ↓ step it, Enter or leaving keeps it, Esc puts back
  const part = (input) => (input.selectionStart > 2 ? [3, 5] : [0, 2]);
  const stepped = new WeakSet();
  const step = (input, by) => {
    const time = /^(\d{1,2}):(\d{2})$/.exec(input.value.trim());
    if (!time) return false;
    const [from, to] = part(input), hour = from === 0, two = (n) => String(n).padStart(2, "0");
    input.value = `${two((Number(time[1]) + (hour ? by : 0) + 24) % 24)}:${two((Number(time[2]) + (hour ? 0 : by) + 60) % 60)}`;
    input.setSelectionRange(from, to);
    return true;
  };
  const commit = (input) => { if (stepped.delete(input)) input.dispatchEvent(new Event("change", { bubbles: true })); };
  document.addEventListener("click", (e) => {
    const input = near(e.target, "input.clock");
    if (input && /^\d{2}:\d{2}$/.test(input.value)) input.setSelectionRange(...part(input));
  });
  document.addEventListener("keydown", (e) => {
    const input = near(e.target, "input.clock");
    if (!input) return;
    if (e.key === "Escape") {
      stepped.delete(input);
      if (input.value !== input.defaultValue) { input.value = input.defaultValue; input.dispatchEvent(new Event("change", { bubbles: true })); }
    } else if ((e.key === "ArrowUp" || e.key === "ArrowDown") && step(input, e.key === "ArrowUp" ? 1 : -1)) {
      e.preventDefault();
      stepped.add(input);
    } else if (e.key === "Enter") commit(input);
  });
  document.addEventListener("focusout", (e) => { const input = near(e.target, "input.clock"); if (input) commit(input); });

  // ----- the statuses of the project fill every Jira moves list; one in force that the project no longer has stays
  const fill = (box) => {
    const names = (box.dataset.names || "").split("\n").filter(Boolean);
    if (!names.length) return;                          // not read yet: the one in force stays the only choice
    document.querySelectorAll("select[data-statuses]").forEach((select) => {
      const now = select.value, gone = names.length && now !== "—" && !names.includes(now);
      const none = select.dataset.statuses;
      select.replaceChildren(...(none ? [new Option(none, "—")] : []), ...names.map((name) => new Option(name, name)), ...(gone ? [new Option(`${now} · gone`, now)] : []));
      select.value = now;
      tell(select);
    });
  };

  // ----- the effort's Default names the effort of the row's model
  document.addEventListener("change", (e) => {
    const model = e.target.matches?.('select[name$=".model"]') ? e.target : null, row = model && near(model, ".mrow");
    const effort = row?.querySelector("select[data-follows]"), word = effort && JSON.parse(effort.dataset.follows)[model.value];
    if (!word) return;
    effort.querySelector("option[value=default]").textContent = `Default · ${word}`;
    tell(effort);
  });

  // ----- a click on the empty part of a row's value side focuses its one-line field (the field is a line, a small target)
  document.addEventListener("click", (e) => {
    if (!e.target.matches?.(".field .controls, .field .control")) return;
    e.target.closest(".controls").querySelector("input[type=text]:not(:disabled), input[type=number]:not(:disabled), input[type=password]:not(:disabled)")?.focus();
  });

  // ----- a part that is live only while its switch is on: grey and not sent while it is off. The first tick of a switch
  // saved off, with every part empty, fills the parts that name a start (`data-start`, what Save writes for them then)
  document.addEventListener("change", (e) => {
    const on = e.target;
    if (on.type !== "checkbox" || !on.name) return;
    const parts = [...document.querySelectorAll(`[data-gate="${on.name}"]`)];
    parts.forEach((part) => { part.disabled = !on.checked; });
    const starts = parts.filter((part) => part.dataset.start);
    if (!on.checked || on.defaultChecked || !starts.length || parts.some((part) => part.value)) return;
    starts.forEach((part) => { part.value = part.dataset.start; tell(part); });
    starts[0].dispatchEvent(new Event("change", { bubbles: true }));   // the form's check counts the filled parts
  });

  new MutationObserver((changes) => changes.forEach((change) => change.addedNodes.forEach((node) => {
    if (node.nodeType !== 1) return;
    const box = node.matches("#jira-statuses[data-names]") ? node : node.querySelector?.("#jira-statuses[data-names]");
    if (box) fill(box);
  }))).observe(document.body, { childList: true, subtree: true });
  const box = document.querySelector("#jira-statuses[data-names]");
  if (box) fill(box);
})();
