// ---------- Settings → Rules: a rule dragged by its grip moves only among the rules of its own kind (its zone: the
// order matters only there, the higher wins). Over another group it is refused: the rule lifts in red with the reason
// under it (RULE_PAGE.refused, from bin/rulemodel.py), a dashed red line in that group says "can't drop here", and
// letting go puts it back. Alt+Up and Alt+Down on the grip move it the same way from the keyboard. moved(): after a
// move, as an edit of the form ----------
const ruleDrag = (() => {
  let drag = null;

  // the zone under the pointer ({rank, at}: where "can't drop here" goes); over its own group's header or built-in
  // rows: its own zone; over another group's: that group, under its header (its first zone, or its built-in rows)
  function zoneAt(x, y, root, line) {
    const under = document.elementFromPoint(x, y);
    const grp = under && root.contains(under) ? under.closest(".rr-grp, .rr-new") : null;
    if (!grp) return null;
    if (grp.classList.contains("rr-new")) return {rank: 0, at: grp};
    const zone = under.closest(".rr-zone");
    if (zone) return {rank: Number(zone.dataset.rank), at: zone};
    if (grp.contains(line)) return {rank: Number(line.parentElement.dataset.rank), at: line.parentElement};
    const first = grp.querySelector(".rr-zone");
    return {rank: first ? Number(first.dataset.rank) : 0, at: grp.querySelector(".rr-zone, .rr-fixed")};
  }

  function refuse(text, at) {                           // the lifted rule in red with its reason, the line where it may not go
    const {line} = drag;
    line.classList.toggle("lifted", !!text);
    let err = line.querySelector(":scope > .rr-err");
    if (text && !err) err = line.appendChild(Object.assign(document.createElement("div"), {className: "rr-err"}));
    if (err) { err.textContent = text || ""; err.hidden = !text; }
    document.querySelectorAll(".rr-drop").forEach(mark => mark.remove());
    if (text && at) at.insertAdjacentHTML("beforebegin", '<div class="rr-drop" aria-hidden="true">can\'t drop here</div>');
  }

  function over(e) {
    if (!drag) return;
    const {line, root} = drag, here = zoneAt(e.clientX, e.clientY, root, line), own = line.parentElement;
    if (!here || here.at === own) {
      refuse("");
      const next = [...own.children].find(sib => sib !== line && e.clientY < sib.getBoundingClientRect().top + sib.offsetHeight / 2);
      if (next !== line.nextElementSibling) { own.insertBefore(line, next || null); drag.moved = true; }
      return;
    }
    refuse(RULE_PAGE.refused[`${drag.rank}>${here.rank}`] || "", here.at);
  }

  function end() {
    if (!drag) return;
    const {line, moved, done} = drag;
    refuse("");
    line.classList.remove("moving");
    line.querySelector(".rr-err")?.remove();
    drag = null;
    document.removeEventListener("pointermove", over);
    if (moved) done();
  }

  // root: the rules' block; moved(): after the order changed
  function wire(root, moved) {
    root.addEventListener("pointerdown", e => {
      const grip = e.target.closest(".rr-grip"), line = grip && grip.closest(".ruleline");
      if (!line || e.button !== 0 || line.parentElement.classList.contains("rr-new")) return;
      e.preventDefault();
      end();                                            // a drag whose end was lost (let go outside the window)
      drag = {line, root, rank: Number(line.parentElement.dataset.rank), moved: false, done: moved};
      line.classList.add("moving");
      document.addEventListener("pointermove", over);
      document.addEventListener("pointerup", end, {once: true});
      document.addEventListener("pointercancel", end, {once: true});
    });
    root.addEventListener("keydown", e => {             // Alt+Up, Alt+Down: one place, within its zone
      const grip = e.target.closest(".rr-grip"), line = grip && grip.closest(".ruleline");
      if (!line || !e.altKey || !["ArrowUp", "ArrowDown"].includes(e.key)) return;
      e.preventDefault();
      const to = e.key === "ArrowUp" ? line.previousElementSibling : line.nextElementSibling;
      if (!to) return;
      to.insertAdjacentElement(e.key === "ArrowUp" ? "beforebegin" : "afterend", line);
      grip.focus();
      moved();
    });
  }

  return {wire};
})();
