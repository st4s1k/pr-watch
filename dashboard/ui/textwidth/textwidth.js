// ---------- textwidth: how wide texts are in an element's font, measured from the text itself, never from a box: a
// column as wide as its longest name (ui/rulegroups/), a word's list as wide as its widest choice (ui/wordpick/) ----------
const textWidth = (() => {
  const pen = document.createElement("canvas").getContext("2d");
  // the widest of texts in el's font, in whole px; 0 for none
  return (el, texts) => {
    const style = getComputedStyle(el);
    pen.font = `${style.fontStyle} ${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
    return Math.ceil(Math.max(0, ...texts.map(text => pen.measureText(text).width)));
  };
})();
