// Settings' own script, a small island: the Rules rows (a drag within the rule's kind, Alt+Up and Alt+Down, add, remove,
// what an answer hides), the Repos rows (add a typed or found repo, stop watching one), a field's More and the fold a link or the tour opens. The checks, the saves and the folds' memory are htmx's.
(() => {
  const box = () => document.getElementById("rules-box");
  const rows = () => [...document.querySelectorAll("#rules-box .ruleline")];
  const edited = () => document.querySelector("main form")?.dispatchEvent(new Event("change", { bubbles: true }));
  const VERBS = { none: "are", ask: "are reviewed" };

  // a row's place in the form is its number: what the check answers for it is swapped in under that number
  const number = () => rows().forEach((row, at) => {
    row.querySelector(".rr-found").id = `rf-${at}`;
    row.querySelector(".rr-err").id = `re-${at}`;
  });

  // what the answer shows: its verb, and the switches only where a review can use them
  const shape = (row) => {
    const level = row.querySelector('[name="rules.review_level"]').value;
    row.querySelector(".rr-verb").textContent = VERBS[level] || "get";
    row.querySelectorAll(".rr-opt").forEach((opt) => {
      opt.hidden = level === "none" || (opt.dataset.opt === "auto_approve" && level === "comments");
    });
  };

  // a new rule stands in its tier as soon as its words say which: repo and login 5, repo and group 4, a login 3, a group 2,
  // a repo 1; with neither it waits below (as the server draws it). Saving does not move it: it is already there.
  const rank = (row) => {
    const repo = row.querySelector('[name="rules.repo"]').value, who = row.querySelector('[name="rules.who"]').value.trim();
    const group = JSON.parse(box().dataset.groups || "[]").includes(who);
    return !who ? (repo ? 1 : 0) : repo ? (group ? 4 : 5) : (group ? 2 : 3);
  };
  const settle = (row) => {
    if (row.querySelector('[name="rules.new"]').value !== "1") return;
    const zone = box().querySelector(`.rr-zone[data-rank="${rank(row)}"]`);
    if (zone && row.parentElement !== zone) { zone.append(row); number(); }
  };

  document.addEventListener("change", (event) => {
    const row = event.target.closest?.("#rules-box .ruleline");
    if (!row) return;
    shape(row);
    if (event.target.matches('[name="rules.repo"], [name="rules.who"]')) settle(row);
  });
  document.addEventListener("click", (event) => {
    const root = box();
    if (!root) return;
    if (event.target.closest("#rules-box .rr-add")) {
      const row = root.querySelector("#rule-blank").content.cloneNode(true);
      root.querySelector(".rr-new").append(row);
      number();
      root.querySelector(".rr-new .ruleline:last-child [name='rules.who']").focus();
    }
    const drop = event.target.closest("[data-drop]");
    if (drop) {
      drop.closest(".ruleline").remove();
      number();
      edited();
    }
  });

  // a rule moves only among the rules of its own kind (its zone); over another kind it is refused, with the reason
  let drag = null;
  const refuse = (text, at) => {
    const { line } = drag;
    line.classList.toggle("lifted", !!text);
    let note = line.querySelector(":scope > .rr-note-drag");
    if (text && !note) note = line.appendChild(Object.assign(document.createElement("div"), { className: "rr-err err rr-note-drag" }));
    if (note) { note.textContent = text || ""; note.hidden = !text; }
    document.querySelectorAll(".rr-drop").forEach((mark) => mark.remove());
    if (text && at) at.insertAdjacentHTML("beforebegin", '<div class="rr-drop" aria-hidden="true">can\'t drop here</div>');
  };
  const zoneAt = (x, y, line) => {
    const under = document.elementFromPoint(x, y);
    const zone = under && box().contains(under) ? under.closest(".rr-zone") : null;
    return zone && zone !== line.parentElement ? zone : null;
  };
  const over = (event) => {
    if (!drag) return;
    const { line } = drag;
    const other = zoneAt(event.clientX, event.clientY, line);
    if (other) {
      refuse(JSON.parse(box().dataset.refused)[`${drag.rank}>${other.dataset.rank}`] || "", other);
      return;
    }
    refuse("");
    const own = line.parentElement;
    const next = [...own.children].find((sib) => sib !== line && sib.classList.contains("ruleline") && event.clientY < sib.getBoundingClientRect().top + sib.offsetHeight / 2);
    if (next !== line.nextElementSibling) { own.insertBefore(line, next || null); drag.moved = true; }
  };
  const end = () => {
    if (!drag) return;
    const { line, moved } = drag;
    refuse("");
    line.classList.remove("moving");
    line.querySelector(":scope > .rr-note-drag")?.remove();
    drag = null;
    document.removeEventListener("pointermove", over);
    if (moved) { number(); edited(); }
  };
  document.addEventListener("pointerdown", (event) => {
    const line = event.target.closest?.(".rr-grip")?.closest(".ruleline");
    if (!line || event.button !== 0 || line.parentElement.classList.contains("rr-new")) return;
    event.preventDefault();
    end();
    drag = { line, rank: Number(line.parentElement.dataset.rank), moved: false };
    line.classList.add("moving");
    document.addEventListener("pointermove", over);
    document.addEventListener("pointerup", end, { once: true });
    document.addEventListener("pointercancel", end, { once: true });
  });
  document.addEventListener("keydown", (event) => {
    const grip = event.target.closest?.(".rr-grip");
    const line = grip?.closest(".ruleline");
    if (!line || !event.altKey || !["ArrowUp", "ArrowDown"].includes(event.key)) return;
    event.preventDefault();
    const to = event.key === "ArrowUp" ? line.previousElementSibling : line.nextElementSibling;
    if (!to?.classList.contains("ruleline")) return;
    to.insertAdjacentElement(event.key === "ArrowUp" ? "beforebegin" : "afterend", line);
    grip.focus();
    number();
    edited();
  });

  // the Repos rows: a row's place in the form is its number, as the check names the error under it
  const repoRows = () => [...document.querySelectorAll("#repo-list .repo-row")];
  // Stop watching greys the row, with Undo, until Save: its fields are off, so the form does not send it
  const holdRepo = (row, stopped) => {
    row.classList.toggle("stopped", stopped);
    row.querySelectorAll("input").forEach((input) => { input.disabled = stopped; });
    row.querySelector(".rundo")?.remove();
    if (stopped) {
      row.insertAdjacentHTML("beforeend", '<div class="rundo"><span>Stops watching when you Save.</span> <button type="button" class="linkbtn" data-undo-stop>Undo</button></div>');
      row.querySelector("details")?.removeAttribute("open");
    }
    renumber();
    edited();
  };
  const renumber = () => repoRows().filter((row) => !row.classList.contains("stopped")).forEach((row, at) => { row.querySelector(".err").id = `e-repo-${at}`; });
  const addRepo = (given) => {
    const repo = given.trim();
    const said = document.getElementById("repo-add-err");
    const same = repoRows().filter((row) => row.dataset.repo.toLowerCase() === repo.toLowerCase());
    if (same.length && same.every((row) => row.classList.contains("stopped"))) { holdRepo(same[0], false); return; }   // watched again: Undo
    const twin = same.length > 0;
    said.textContent = !repo ? "Type owner/name, or search yours." : twin ? `${repo} is already in the list.` : "";
    said.hidden = !said.textContent;
    if (said.textContent) return;
    const row = document.getElementById("repo-blank").content.cloneNode(true);
    const own = row.querySelector(".repo-row");
    own.dataset.repo = repo;
    row.querySelector('[name="repos.repo"]').value = repo;
    row.querySelector(".rname").textContent = repo.split("/").pop();
    row.querySelector(".rfull").textContent = repo;
    row.querySelector('[name="repos.name"]').value = repo.split("/").pop();
    row.querySelector('[name="repos.auto_review"][type=checkbox]').setAttribute("aria-label", `Auto review ${repo}`);
    row.querySelector("[data-stop-repo]").setAttribute("aria-label", `Stop watching ${repo}`);
    row.querySelector(".rstopname").textContent = repo.split("/").pop();
    document.getElementById("repo-list").append(row);
    document.getElementById("repo-find").value = "";
    document.getElementById("repo-found").replaceChildren();
    renumber();
    edited();
  };
  document.addEventListener("click", (event) => {
    if (event.target.closest("#repo-add")) addRepo(document.getElementById("repo-find").value);
    const pick = event.target.closest(".rpick");
    if (pick) addRepo(pick.dataset.repo);
    const stop = event.target.closest("[data-stop-repo]");
    if (stop) holdRepo(stop.closest(".repo-row"), true);
    const undo = event.target.closest("[data-undo-stop]");
    if (undo) holdRepo(undo.closest(".repo-row"), false);
  });
  document.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || event.target.id !== "repo-find") return;
    event.preventDefault();
    addRepo(event.target.value);
  });

  // Copy on Phone: the address to the clipboard (a plain page on the network has no clipboard API: select and copy)
  document.addEventListener("click", (event) => {
    const copy = event.target.closest("#phone-copy");
    if (!copy) return;
    const text = copy.dataset.copy;
    const done = () => { copy.textContent = "Copied"; };
    if (navigator.clipboard) { navigator.clipboard.writeText(text).then(done, () => {}); return; }
    const range = document.createRange();
    range.selectNodeContents(document.getElementById("phone-url"));
    getSelection().removeAllRanges();
    getSelection().addRange(range);
    if (document.execCommand("copy")) done();
  });

  // a link that names a setting (/settings/<section>#<setting>), the tour and Search open the fold the setting sits in
  const reveal = (id) => {
    const target = id ? document.getElementById(id) : null;
    const fold = target?.closest("details.advanced");
    if (fold && !fold.open) fold.open = true;
    target?.scrollIntoView?.({ block: "center" });
    target?.querySelector("button[data-dd]:not(:disabled), input:not([type=hidden]):not(:disabled), textarea")?.focus({ preventScroll: true });
    return !!target;
  };
  window.prwatchReveal = reveal;
  addEventListener("hashchange", () => reveal(decodeURIComponent(location.hash.slice(1))));
  rows().forEach(shape);

  // a field's More opens the rest of its help in place (a button, not <details>: the app's window is WebKit)
  document.addEventListener("click", (e) => {
    const more = e.target.closest?.(".fhelp .more");
    if (!more) return;
    const rest = document.getElementById(more.getAttribute("aria-controls"));
    rest.hidden = !rest.hidden;
    more.setAttribute("aria-expanded", String(!rest.hidden));
  });

  // the answer of a press that asks (Check, Jira's Test and Save, Add them for me, Open SKILL.md): the button's busy word
  // ("Checking…", "Testing…", "Saving…") while it asks, why when PR Watch did not answer or refused the press from a phone
  // (the guard's words, `guard.rs`), and gone at an edit (the asking stops with it: an answer for the old values never
  // lands beside the new ones)
  const answer = (e) => (e.detail.target?.classList?.contains("result") ? e.detail.target : null);
  // a Claude Code switch, a button of Your instructions and Phone's switch have no answer of their own: why goes in
  // their red line
  const redLine = (pressed) => (pressed.matches?.("input[type=checkbox], button")
    ? pressed.closest(".extra, #instructions-box, #phone-box")?.querySelector(":scope > .err") : null);
  document.addEventListener("htmx:beforeRequest", (e) => {
    if (answer(e)) answer(e).textContent = e.detail.elt.dataset.busy || "Checking…";
  });
  ["htmx:sendError", "htmx:responseError"].forEach((failed) => document.addEventListener(failed, (e) => {
    const pressed = e.detail.elt, why = answer(e) || redLine(pressed);
    if (!why) return;
    const isSwitch = pressed.type === "checkbox";
    if (isSwitch) pressed.checked = !pressed.checked;   // nothing changed: the box goes back
    why.textContent = e.detail.xhr?.responseText?.includes("only on the computer itself")
      ? "This works only on the computer itself."
      : isSwitch ? "PR Watch did not answer. Try again." : `PR Watch did not answer. Press ${pressed.textContent.trim()} again.`;
  }));
  // the buttons that ask into an answer: by its id (Jira's Test and Save share one), else the button before it
  const askers = (said) => (said.id ? [...document.querySelectorAll(`[hx-target="#${said.id}"]`)] : [said.previousElementSibling]);
  ["input", "change"].forEach((edit) => document.addEventListener(edit, (e) => {
    if (!e.target.closest?.("main form")) return;
    document.querySelectorAll("main .result").forEach((said) => {
      askers(said).forEach((button) => htmx.trigger(button, "htmx:abort"));
      said.replaceChildren();
    });
  }));

  // Search filters as you type: a pause in the typing sends it, and the cursor comes back to the end of the field
  const search = document.querySelector(".cfghead input[type=search]");
  if (search) {
    let waiting = 0;
    search.addEventListener("input", () => { clearTimeout(waiting); waiting = setTimeout(() => search.form.requestSubmit(), 300); });
    if (search.value) { search.focus(); search.setSelectionRange(search.value.length, search.value.length); }
  }
  reveal(decodeURIComponent(location.hash.slice(1)));
})();
