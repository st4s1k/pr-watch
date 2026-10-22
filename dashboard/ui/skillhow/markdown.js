// ---------- Markdown for a skill's steps: the part of it SKILL.md files use, as HTML ----------
// Headings (### and below), paragraphs, bullet and numbered lists (nested by indent), tables, code fences, quotes,
// **bold**, *italic*, `code`, and links to http(s) addresses; a link to a file shows as its words. Everything is
// escaped first: the text is a file on this Mac, never trusted. Used by ui/skillhow/skillhow.js.
const skillMarkdown = (() => {
  const ITEM = /^(\s*)([-*]|\d+\.)\s+(.*)$/, FENCE = /^\s*```/;
  const indentOf = line => line.length - line.trimStart().length;
  const cells = row => row.trim().replace(/^\||\|$/g, "").split(/(?<!\\)\|/).map(c => c.trim().replace(/\\\|/g, "|"));

  function inline(raw) {
    const kept = [];
    let text = esc(raw).replace(/`([^`]+)`/g, (_, code) => `\u0000${kept.push(`<code>${code}</code>`) - 1}\u0000`);
    text = text.replace(/\*\*([^*]+)\*\*/g, "<b>$1</b>").replace(/(^|[\s(])\*([^*\s][^*]*?)\*(?=$|[\s).,;:!?])/g, "$1<i>$2</i>");
    text = text.replace(/\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)/g, '<a href="$2" target="_blank" rel="noopener">$1</a>')
      .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1");
    return text.replace(/\u0000(\d+)\u0000/g, (_, at) => kept[at]);
  }

  function fenced(lines, at) {                          // [<pre>, the line after the closing fence]
    const code = [];
    let i = at + 1;
    while (i < lines.length && !FENCE.test(lines[i])) code.push(lines[i++]);
    return [`<pre><code>${esc(code.join("\n"))}</code></pre>`, i + 1];
  }

  function table(lines, at) {
    let i = at;
    const rows = [];
    while (i < lines.length && /^\s*\|/.test(lines[i])) rows.push(lines[i++]);
    const head = cells(rows[0]), body = rows.slice(/^[\s|:-]+$/.test(rows[1] || "") ? 2 : 1).map(cells);
    return [`<table><thead><tr>${head.map(c => `<th>${inline(c)}</th>`).join("")}</tr></thead><tbody>`
      + body.map(r => `<tr>${r.map(c => `<td>${inline(c)}</td>`).join("")}</tr>`).join("") + "</tbody></table>", i];
  }

  function item(first, rest) {                          // an item: its own words, then a nested list or fence
    const cut = rest.findIndex(line => ITEM.test(line) || FENCE.test(line)), own = cut < 0 ? rest : rest.slice(0, cut);
    const nested = cut < 0 ? [] : rest.slice(cut), pad = Math.min(...nested.filter(l => l.trim()).map(indentOf), 99);
    return `<li>${inline([first, ...own.map(l => l.trim())].join(" "))}${nested.length ? blocks(nested.map(l => l.slice(Math.min(pad, indentOf(l))))) : ""}</li>`;
  }

  function list(lines, at) {
    const base = ITEM.exec(lines[at])[1].length, tag = /\d/.test(ITEM.exec(lines[at])[2]) ? "ol" : "ul", items = [];
    let i = at;
    while (i < lines.length) {
      const m = ITEM.exec(lines[i]);
      if (!m || m[1].length !== base) break;
      const rest = [];
      for (i++; i < lines.length && lines[i].trim() && !(ITEM.test(lines[i]) && indentOf(lines[i]) <= base); i++) rest.push(lines[i]);
      items.push(item(m[3], rest));
      let next = i;
      while (next < lines.length && !lines[next].trim()) next++;
      if (next < lines.length && ITEM.test(lines[next]) && indentOf(lines[next]) === base) i = next;
    }
    return [`<${tag}>${items.join("")}</${tag}>`, i];
  }

  function blocks(lines) {
    const out = [];
    let i = 0;
    while (i < lines.length) {
      const line = lines[i];
      let made = null;
      if (!line.trim()) { i++; continue; }
      if (FENCE.test(line)) made = fenced(lines, i);
      else if (/^\s*\|/.test(line)) made = table(lines, i);
      else if (ITEM.test(line)) made = list(lines, i);
      else if (/^#{3,6} /.test(line)) made = [`<h4>${inline(line.replace(/^#+ /, ""))}</h4>`, i + 1];
      else if (/^>/.test(line)) {
        const quote = [];
        let j = i;
        while (j < lines.length && /^>/.test(lines[j])) quote.push(lines[j++].replace(/^>\s?/, ""));
        made = [`<blockquote>${blocks(quote)}</blockquote>`, j];
      } else if (/^(---+|\*\*\*+)$/.test(line.trim())) made = ["", i + 1];
      else {
        const text = [];
        let j = i;
        while (j < lines.length && lines[j].trim() && !FENCE.test(lines[j]) && !/^\s*\|/.test(lines[j]) && !/^#{3,6} /.test(lines[j]) && !(j > i && ITEM.test(lines[j]))) text.push(lines[j++].trim());
        made = [`<p>${inline(text.join(" "))}</p>`, j];
      }
      out.push(made[0]);
      i = made[1];
    }
    return out.join("");
  }

  return {html: text => blocks(String(text).split("\n"))};
})();
