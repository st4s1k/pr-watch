// ---------- chattext: a chat message's text as HTML: **bold**, `code`, [links](https://…), lists, quotes ----------
// The text is escaped first (the page's esc), so nothing a session or you wrote runs; only http(s) links are links.
// A line of "- " or "* " is a bullet, of "1. " a numbered item, of "> " a quote; the rest is paragraphs, a single
// line break kept. html(text, tail) puts an HTML string (the time's spacer) at the end of the last line, inside the
// last block. The session's say and ask and your own messages draw through it (ui/chat/).
const chatText = (() => {
  const inline = text => esc(text).replace(/`([^`]+)`/g, "<code>$1</code>").replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, '<a href="$2" target="_blank" rel="noopener">$1</a>');
  const KINDS = [[/^[-*] +(.*)/, "ul"], [/^\d+[.)] +(.*)/, "ol"], [/^> ?(.*)/, "blockquote"]];
  const kindOf = line => { for (const [pattern, tag] of KINDS) { const found = line.match(pattern); if (found) return [tag, found[1]]; } return ["p", line]; };
  function html(text, tail = "") {                                 // blocks of one kind in a row become one list, quote or paragraph
    const blocks = [];
    for (const line of String(text || "").split("\n")) {
      if (!line.trim()) { blocks.push(null); continue; }
      const [tag, body] = kindOf(line), last = blocks[blocks.length - 1];
      if (last && last.tag === tag) last.lines.push(body); else blocks.push({tag, lines: [body]});
    }
    const shown = blocks.filter(Boolean);
    if (!shown.length) return tail ? `<p>${tail}</p>` : "";
    return shown.map(({tag, lines}, i) => {
      const end = i === shown.length - 1 ? tail : "";
      return tag === "ul" || tag === "ol"
        ? `<${tag}>${lines.map((line, j) => `<li>${inline(line)}${j === lines.length - 1 ? end : ""}</li>`).join("")}</${tag}>`
        : `<${tag}>${lines.map(inline).join("<br>")}${end}</${tag}>`;
    }).join("");
  }
  return {html};
})();
