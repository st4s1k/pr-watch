// A field's red text as you type: the page checks what is typed with the server's own rules (`fields::page()`, sent in
// the data-rules of #field-rules), so the words show at the keystroke. It is the twin of `fields::broken`; the server's check follows and
// still owns the rows, the grid, the dot and the bar. Save applies the server's rule.
(() => {
  let rules;
  const ruleOf = (name) => (rules ??= JSON.parse(document.getElementById("field-rules")?.dataset.rules || "{}"))[name];
  const WHOLE = /^[+-]?\d+$/, I64 = 2n ** 63n; // Save reads a whole number as an i64 (`fields::whole`)

  const fits = (rule, text) => {
    if (text === "") return !rule.required;
    if (rule.required) return true;
    if (rule.match) return new RegExp(rule.match).test(text);
    if (!WHOLE.test(text) || BigInt(text) >= I64 || BigInt(text) < -I64) return false;
    const n = Number(text);
    return (n >= rule.least || (rule.off && n === 0)) && (rule.most === undefined || n <= rule.most);
  };

  // a time field's hidden seconds are filled by controls.js in the capture phase, before this runs
  const check = (e) => {
    const field = e.target.closest?.(".field");
    field?.querySelectorAll("[name]:not(:disabled)").forEach((el) => {
      const rule = ruleOf(el.name), out = rule && document.getElementById(`e-${el.name.replace(/\./g, "_")}`);
      if (out) out.textContent = fits(rule, el.value.trim()) ? "" : rule.rule;
    });
  };
  ["input", "change"].forEach((type) => document.addEventListener(type, check));
})();
