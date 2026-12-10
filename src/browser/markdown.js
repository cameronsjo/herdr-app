// browser.markdown's converter (markdown.rs, CAM-2836). One arrow function:
// markdown.rs calls it with the scope in the engine's isolated world, so it
// reads the page's DOM and none of the page's globals. It answers
// { title, markdown } or { error }. No dependencies: it handles the common
// HTML a reader wants (headings, text, links, lists, code, quotes, tables,
// images) and drops the rest.
(scope) => {
  const LIMIT = 1000000;
  const SKIP = new Set(["SCRIPT", "STYLE", "NOSCRIPT", "TEMPLATE", "SVG", "CANVAS", "IFRAME", "OBJECT", "EMBED", "VIDEO", "AUDIO",
    "INPUT", "BUTTON", "SELECT", "TEXTAREA", "DIALOG", "HEAD", "LINK", "META"]);
  // Dropped from "main" only: the page's frame around its content.
  const FRAME = new Set(["NAV", "FOOTER", "ASIDE", "FORM"]);
  const FRAME_ROLES = new Set(["navigation", "banner", "contentinfo", "complementary", "search", "dialog", "alert"]);
  const NOISE = /(^|[\s_-])(ads?|advert\w*|promo\w*|sponsor\w*|share|sharing|social|related|newsletter|subscribe|cookie\w*|consent|comments?|breadcrumbs?|sidebar|popup|modal|banner)($|[\s_-])/i;
  const BLOCK = new Set(["ADDRESS", "ARTICLE", "ASIDE", "BLOCKQUOTE", "BODY", "DD", "DETAILS", "DIV", "DL", "DT", "FIELDSET", "FIGCAPTION",
    "FIGURE", "FOOTER", "FORM", "H1", "H2", "H3", "H4", "H5", "H6", "HEADER", "HR", "LI", "MAIN", "NAV", "OL", "P", "PRE", "SECTION",
    "SUMMARY", "TABLE", "UL", "TR", "TD", "TH", "TBODY", "THEAD", "TFOOT", "CAPTION", "HGROUP"]);
  const main = scope === "main";
  // A selection is converted from a detached copy (the page never sees it),
  // where styles don't answer: the person saw what they selected.
  const detached = scope === "selection";

  const hidden = (el) => {
    if (el.hidden) return true;
    if (detached) return false;
    if (typeof el.checkVisibility === "function") return !el.checkVisibility({ visibilityProperty: true, opacityProperty: true });
    const s = el.ownerDocument.defaultView?.getComputedStyle(el);
    return !!s && (s.display === "none" || s.visibility === "hidden" || s.opacity === "0");
  };
  const skipped = (el) => {
    if (SKIP.has(el.tagName.toUpperCase())) return true;
    if (hidden(el)) return true;
    if (!main) return false;
    if (FRAME.has(el.tagName) || FRAME_ROLES.has(el.getAttribute("role") || "")) return true;
    const label = (el.id || "") + " " + (typeof el.className === "string" ? el.className : "");
    return NOISE.test(label) && el.textContent.length < 2000;
  };

  // "main": the element whose paragraphs hold the most text (each <p> counts
  // whole for its parent, half for its grandparent), unless an <article> or
  // <main> already holds most of it.
  const pickMain = () => {
    const body = document.body;
    if (!body) return null;
    const text = (el) => el.innerText?.length ?? el.textContent.length;
    const marked = [...document.querySelectorAll("article, main, [role=main]")].filter((e) => !hidden(e));
    const best = marked.sort((a, b) => text(b) - text(a))[0];
    const scores = new Map();
    for (const p of body.querySelectorAll("p, pre, li")) {
      const n = p.textContent.trim().length;
      if (n < 25) continue;
      const parent = p.parentElement, grand = parent?.parentElement;
      if (parent) scores.set(parent, (scores.get(parent) || 0) + n);
      if (grand) scores.set(grand, (scores.get(grand) || 0) + n / 2);
    }
    let top = null, score = 0;
    for (const [el, s] of scores) if (s > score) { top = el; score = s; }
    if (best && (!top || best.contains(top) || text(best) >= score)) return best;
    return top || best || body;
  };

  const esc = (t) => t.replace(/([\\`*\[\]])/g, "\\$1").replace(/<(?=[A-Za-z\/!?])/g, "\\<").replace(/(^|\s)_|_(\s|$)/g, (m) => m.replace("_", "\\_"));
  const lineStart = (t) => t.replace(/^(\s*)([#>+-]|\d+[.)])(?=\s)/gm, "$1\\$2");
  const fence = (t, min) => { let n = min; for (const m of t.match(/`+/g) || []) n = Math.max(n, m.length + 1); return "`".repeat(n); };
  const url = (u) => (u && !/^(javascript|data|vbscript):/i.test(u) ? u.replace(/[()\s]/g, (c) => encodeURIComponent(c)) : "");
  const wrap = (mark, t) => { const m = t.match(/^(\s*)([\s\S]*?)(\s*)$/); return m[2] ? m[1] + mark + m[2] + mark + m[3] : t; };

  // Inline markdown of a node's children: whitespace collapsed, marks kept.
  const inline = (node) => inlineOf(node.childNodes);
  const inlineOf = (nodes) => {
    let out = "";
    for (const c of nodes) {
      if (c.nodeType === 3) { out += esc(c.data.replace(/\s+/g, " ")); continue; }
      if (c.nodeType !== 1 || skipped(c)) continue;
      const tag = c.tagName.toUpperCase();
      if (tag === "BR") { out += "  \n"; continue; }
      if (tag === "IMG") { out += image(c); continue; }
      if (tag === "CODE" || tag === "KBD" || tag === "SAMP") {
        const t = c.textContent.replace(/\s+/g, " ");
        if (t.trim()) { const f = fence(t, 1); out += f + (t.startsWith("`") || t.endsWith("`") ? " " + t + " " : t) + f; }
        continue;
      }
      const inner = inline(c);
      if (tag === "STRONG" || tag === "B") out += wrap("**", inner);
      else if (tag === "EM" || tag === "I") out += wrap("_", inner);
      else if (tag === "S" || tag === "DEL" || tag === "STRIKE") out += wrap("~~", inner);
      else if (tag === "A") {
        const href = url(c.href);
        const text = inner.trim();
        if (!href || !text) { out += inner; continue; }
        const lead = inner.match(/^\s*/)[0], trail = inner.match(/\s*$/)[0];
        out += lead + "[" + text.replace(/\s*\n\s*/g, " ") + "](" + href + ")" + trail;
      } else out += inner;
    }
    return out;
  };
  const image = (img) => {
    const src = url(img.currentSrc || img.src);
    if (!src) return "";
    return `![${esc((img.alt || "").replace(/\s+/g, " ").trim())}](${src})`;
  };
  const clean = (t) => t.replace(/[ \t]+\n/g, (m) => (m.startsWith("  ") ? "  \n" : "\n")).replace(/^[ \t]+|[ \t]+$/g, "");

  const indent = (t, first, rest) => t.split("\n").map((l, i) => (i === 0 ? first : l ? rest : "") + l).join("\n");
  const list = (el, depth) => {
    const ordered = el.tagName.toUpperCase() === "OL";
    let n = Number.parseInt(el.getAttribute("start") || "1", 10) || 1;
    const items = [];
    for (const li of el.children) {
      if (li.tagName.toUpperCase() !== "LI" || skipped(li)) continue;
      const mark = ordered ? `${n++}. ` : "- ";
      // A nested list sits right under its item's text, not a paragraph away.
      const body = blocks(li, depth + 1).trim().replace(/\n\n(?=- |\d+\. )/g, "\n");
      items.push(indent(body || "", mark, " ".repeat(mark.length)));
    }
    return items.join("\n");
  };
  const table = (el) => {
    const rows = [...el.querySelectorAll("tr")].filter((r) => r.closest("table") === el && !skipped(r));
    if (!rows.length) return "";
    const cells = rows.map((r) => [...r.children].filter((c) => /^T[HD]$/i.test(c.tagName))
      .map((c) => clean(inline(c)).replace(/\s*\n\s*/g, " ").replace(/\|/g, "\\|") || " "));
    const width = Math.max(...cells.map((r) => r.length));
    if (!width) return "";
    const line = (r) => "| " + Array.from({ length: width }, (_, i) => r[i] ?? " ").join(" | ") + " |";
    return [line(cells[0]), "| " + Array(width).fill("---").join(" | ") + " |", ...cells.slice(1).map(line)].join("\n");
  };
  const pre = (el) => {
    const code = el.querySelector("code");
    const cls = (el.className + " " + (code?.className || "")).match(/(?:lang(?:uage)?-)([\w#+.-]+)/i);
    const text = el.textContent.replace(/\n$/, "");
    const f = fence(text, 3);
    return f + (cls ? cls[1] : "") + "\n" + text + "\n" + f;
  };

  // An inline element wrapping blocks (a card's <a>, a custom element) is a block itself.
  const BLOCK_QUERY = [...BLOCK].map((t) => t.toLowerCase()).join(",");
  const holdsBlocks = (el) => el.querySelector(BLOCK_QUERY) !== null;

  // Block markdown of a node's children, paragraphs split by a blank line.
  const blocks = (node, depth = 0) => {
    const parts = [];
    let run = [];
    const flush = () => {
      const t = lineStart(clean(inlineOf(run)));
      if (t.trim()) parts.push(t.trim());
      run = [];
    };
    for (const c of node.childNodes) {
      if (c.nodeType === 1 && skipped(c)) continue;
      if (c.nodeType !== 1 || (!BLOCK.has(c.tagName.toUpperCase()) && !holdsBlocks(c))) { run.push(c); continue; }
      flush();
      const tag = c.tagName.toUpperCase();
      let t = "";
      if (/^H[1-6]$/.test(tag)) { const h = clean(inline(c)).replace(/\s*\n\s*/g, " ").trim(); t = h ? "#".repeat(+tag[1]) + " " + h : ""; }
      else if (tag === "UL" || tag === "OL") t = list(c, depth);
      else if (tag === "PRE") t = pre(c);
      else if (tag === "TABLE") t = table(c);
      else if (tag === "HR") t = "---";
      else if (tag === "BLOCKQUOTE") { const q = blocks(c, depth).trim(); t = q ? q.split("\n").map((l) => (l ? "> " + l : ">")).join("\n") : ""; }
      else if (tag === "DT") { const d = clean(inline(c)).trim(); t = d ? "**" + d + "**" : ""; }
      else if (tag === "FIGCAPTION") { const d = clean(inline(c)).trim(); t = d ? "_" + d + "_" : ""; }
      else t = blocks(c, depth).trim();
      if (t) parts.push(t);
    }
    flush();
    return parts.join("\n\n");
  };

  let root;
  if (scope === "selection") {
    const sel = document.getSelection();
    if (!sel || sel.isCollapsed || !sel.rangeCount) return { error: "nothing is selected on the page" };
    const at = sel.getRangeAt(0).commonAncestorContainer;
    const inPre = (at.nodeType === 1 ? at : at.parentElement)?.closest("pre");
    if (inPre) {
      const text = sel.toString().replace(/\n$/, "");
      const f = fence(text, 3);
      return { title: "", markdown: f + "\n" + text + "\n" + f, truncated: false };
    }
    // A copy in an inert document: nothing in it loads or runs, and the page can't observe it.
    const inert = document.implementation.createHTMLDocument("");
    const base = inert.createElement("base"); // relative links and images resolve as on the page
    base.href = document.baseURI;
    inert.head.appendChild(base);
    root = inert.createElement("div");
    for (let i = 0; i < sel.rangeCount; i++) root.appendChild(root.ownerDocument.importNode(sel.getRangeAt(i).cloneContents(), true));
  } else root = main ? pickMain() : document.body;
  if (!root) return { error: "the page has no body yet" };
  let md = blocks(root);
  md = md.replace(/\n{3,}/g, "\n\n").trim();
  const title = (document.title || "").replace(/\s+/g, " ").trim();
  if (scope !== "selection" && title && !/^# /m.test(md)) md = "# " + esc(title) + (md ? "\n\n" + md : "");
  if (!md) return { error: "the page has no text to convert" };
  const truncated = md.length > LIMIT;
  if (truncated) md = md.slice(0, LIMIT);
  return { title, markdown: md, truncated };
}
