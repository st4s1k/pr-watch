// ---------- The light on a running review's large step goes on through a redraw ----------
// A redrawn card's new step line would start its sweep (reviewrail.css) over; each sweep runs on the page's clock.
document.addEventListener("animationstart", event => {
  if (event.animationName !== "stepsweep") return;
  event.target.getAnimations().forEach(a => { if (a.animationName === "stepsweep") a.startTime = 0; });
});
