// ---------- chattext: a text as HTML, as Jira shows it: # headings, **bold**, *single stars* (bold, as unwrap in crates/features/jira/src/create.rs sends them), `code`, [links](https://…), lists, tables, quotes ----------
// The text is escaped first (the page's esc), so nothing a session or you wrote runs; only http(s) links are links.
// The blocks are those of crates/core/src/jira/adf.rs (a ticket's body to Jira): a line of "#" is a heading, "- " or "* " a
// bullet, "1. " a numbered item, "|" a table row (the |---| line is left out), "```" opens a code block; "> " is a quote;
// the rest is paragraphs, a single line break kept. html(text, tail) puts an HTML string (the time's spacer) at the end
// of the last line, inside the last block. The chat bubbles and the New ticket draft card draw through it (ui/chat/, ui/draftpreview/).
const chatText = (() => {
  const marked = text => text.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>").replace(/\*([^*\s]+(?:\s+[^*\s]+)*)\*/g, "<strong>$1</strong>")
    .replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, '<a href="$2" target="_blank" rel="noopener">$1</a>');
  const inline = text => esc(text).split(/(`[^`]+`)/).map((part, at) => at % 2 ? `<code>${part.slice(1, -1)}</code>` : marked(part)).join("");
  const cells = line => line.trim().replace(/^\||\|$/g, "").split("|").map(cell => cell.trim());
  const RULE = /^\|[\s:|-]+\|$/;
  const KINDS = [[/^(#{1,6}) *(.*)/, "h"], [/^[-*] +(.*)/, "ul"], [/^(\d+)[.)] +(.*)/, "ol"], [/^> ?(.*)/, "blockquote"]];
  const kindOf = line => {
    for (const [pattern, tag] of KINDS) {
      const found = line.match(pattern);
      if (!found) continue;
      if (tag === "h") return ["h" + found[1].length, found[2]];
      return tag === "ol" ? [tag, found[2], +found[1]] : [tag, found[1]];
    }
    return ["p", line];
  };
  function parse(text) {                                           // [{tag, lines}]: blocks of one kind in a row become one list, quote or paragraph
    const blocks = [], rows = String(text || "").split("\n");
    for (let at = 0; at < rows.length; at++) {
      const line = rows[at];
      if (!line.trim()) { blocks.push(null); continue; }
      if (line.startsWith("```")) {
        const code = [];
        while (++at < rows.length && !rows[at].startsWith("```")) code.push(rows[at]);
        blocks.push({tag: "pre", lines: code}, null);
        continue;
      }
      const table = line.startsWith("|"), [tag, body, number] = table ? ["table", line] : kindOf(line), last = blocks[blocks.length - 1];
      if (last && last.tag === tag && !/^h\d$/.test(tag)) last.lines.push(body); else blocks.push({tag, lines: [body], start: number});
    }
    return blocks.filter(Boolean);
  }
  const draw = {
    pre: ({lines}) => `<pre>${esc(lines.join("\n"))}</pre>`,
    table: ({lines}, end) => {
      const [head, ...body] = lines.filter(line => !RULE.test(line.trim())).map(cells), row = (tag, one) => `<tr>${one.map(cell => `<${tag}>${inline(cell)}</${tag}>`).join("")}</tr>`;
      return `<table>${row("th", head)}${body.map(one => row("td", one)).join("")}</table>${end}`;
    },
    list: ({tag, lines, start}, end) => `<${tag}${tag === "ol" && start > 1 ? ` start="${start}"` : ""}>${lines.map((line, j) => `<li>${inline(line)}${j === lines.length - 1 ? end : ""}</li>`).join("")}</${tag}>`,
  };
  function html(text, tail = "") {
    const shown = parse(text);
    if (!shown.length) return tail ? `<p>${tail}</p>` : "";
    return shown.map((block, i) => {
      const {tag, lines} = block, end = i === shown.length - 1 ? tail : "";
      if (tag === "pre") return draw.pre(block) + end;
      if (tag === "table") return draw.table(block, end);
      if (tag === "ul" || tag === "ol") return draw.list(block, end);
      return `<${tag}>${lines.map(inline).join("<br>")}${end}</${tag}>`;
    }).join("");
  }
  return {html};
})();
