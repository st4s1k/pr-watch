// ---------- The light on a running review's large step goes on through a redraw ----------
// A redrawn card's new step line would start its sweep (reviewrail.css) over; each sweep runs on the page's clock.
// The sweep is two animations (the window and the words in it): both are set, so they stay in step.
const SWEEPING = name => name.startsWith("stepsweep");
document.addEventListener("animationstart", event => {
  if (!SWEEPING(event.animationName)) return;
  event.target.getAnimations({subtree: true}).forEach(a => { if (SWEEPING(a.animationName)) a.startTime = 0; });
});
