// ---------- the tour's tab: a chapter that walks a tab of its own opens it, and yours comes back after ----------
// The maintainer (2026-10-09): "doesn't cover the whole app". A chapter's tab (ui/tourchapters/: My PRs') is open while
// the chapter shows; once the tour leaves it (another chapter, the menu of chapters, Done, Skip, Escape) the tab you
// were on comes back, and your address with it unless something else changed it meanwhile (the app's menu: #settings).
// The page's tab and chooseTab, which draws the page at once.
const tourTab = (() => {
  let yours = null;                                     // {tab, url, shown}: yours, your address, the one the tour set; null: none taken

  function show(chapter) {                              // the chapter now shown; none: the tour left them all
    const want = chapter && chapter.tab;
    if (want && want !== tab) {
      if (!yours) yours = {tab, url: location.href};
      chooseTab(want); yours.shown = location.href;
    } else if (!want && yours) {
      const {tab: back, url, shown} = yours;
      yours = null;
      chooseTab(back, false);
      if (location.href === shown) history.replaceState(null, "", url);
    }
  }

  return {show};
})();
