// ---------- realinput: did the person move the pointer or press a key, or did the page or the window? ----------
// A page loaded or shown under a resting pointer gets a mouseover for what lies under it, and WebKit sends "moves" at
// the same point after a layout; a window made key puts the focus on the page's first item as a Tab would (the app's
// relaunch did, on Automatic review's "?"). So moved() holds only once a pointermove came at another point of the
// screen than the first one the page saw since it loaded or showed, and keyed() only while a key was the last thing
// the person did on the page: a pointer press, the window losing focus or the page hiding ends it. A finger's moves
// are a swipe, never a hover: only the mouse's count. ui/switchhelp/
const realInput = (() => {
  let rest = null, moved = false, keyed = false;       // rest: the first pointermove's screen point
  const onMove = [];                                    // called on the move that makes moved() true
  addEventListener("pointermove", e => {
    if (moved || e.pointerType === "touch") return;
    if (!rest) { rest = [e.screenX, e.screenY]; return; }
    if (e.screenX === rest[0] && e.screenY === rest[1]) return;
    moved = true;
    onMove.forEach(fn => fn(e));
  }, true);
  addEventListener("keydown", () => { keyed = true; }, true);
  addEventListener("pointerdown", () => { keyed = false; }, true);
  addEventListener("blur", () => { keyed = false; });  // the window's own: an element's blur never reaches it
  document.addEventListener("visibilitychange", () => { rest = null; moved = keyed = false; });
  return {moved: () => moved, keyed: () => keyed, onFirstMove: fn => onMove.push(fn)};
})();
