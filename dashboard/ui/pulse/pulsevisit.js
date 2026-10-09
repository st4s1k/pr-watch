// ---------- The dashboard's visits, for the pulse page's "Since" ----------
// The dashboard on the Mac itself tells the server when it opens and each time it shows again (bin/pulse/visit.py):
// the pulse page counts what moved since then. Never the menu-bar panel, the pulse page, the phone, or a dashboard the
// pulse page opened for its cards (the window it names), nor the other pages (the gallery, the setup).
const pulseVisit = (() => {
  const counts = () => ["/", "/index.html"].includes(location.pathname) && /^(127\.0\.0\.1|localhost)$/.test(location.hostname)
    && !pulsePage.on() && window.name !== pulsePage.WINDOW;
  function tell() { if (counts() && !document.hidden) api.post("/api/pulse/visit"); }
  document.addEventListener("DOMContentLoaded", () => {   // the page opened, and each time it shows again
    tell();
    document.addEventListener("visibilitychange", tell);
  });
  return {tell};
})();
