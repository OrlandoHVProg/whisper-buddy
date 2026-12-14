import type { PhrasingContent, Root, RootContent } from "mdast";

// Recognize complete, unambiguous declarations only. Snippets with no fence
// should not turn surrounding prose, lists, or a reference into source code.
const declaration = /^(?:(?:export|pub)\s+)?(?:async\s+)?(?:(?:function|fn|def|func)\s+[\w$]+\s*\(|(?:const|let|var)\s+[\w$]+\s*(?::[^=]+)?=)/;
const fence = /^ {0,3}(?:`{3,}|~{3,})/m;
export function protectSnippets(text: string): string {
  if (fence.test(text) || (!declaration.test(text) && !text.includes("\n"))) return text;
  const lines = text.split(/\r?\n/);
  const out: string[] = [];
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (!declaration.test(line) || line.includes("[cite ") || line.includes("```")) {
      out.push(line);
      continue;
    }
    const start = i;
    const python = /^(?:async )?def /.test(line);
    if (python || line.trimEnd().endsWith("{")) {
      while (i + 1 < lines.length && /^(?:[ \t]|$)/.test(lines[i + 1])) i++;
      if (!python && /^\s*}[;,]?\s*$/.test(lines[i + 1] ?? "")) i++;
    } else {
      while (i + 1 < lines.length && declaration.test(lines[i + 1]) && /[;}]$/.test(lines[i + 1])) i++;
    }
    const block = lines.slice(start, i + 1);
    if (block.some(s => s.includes("[cite ") || s.includes("```")) ||
      (!python && !/[;}]$/.test(block[block.length - 1].trimEnd()))) {
      out.push(...block);
    } else {
      out.push("```" + (python ? "python" : ""), ...block, "```");
    }
  }
  return out.join("\n");
}

// Split top-level soft breaks only. Markdown has already identified lists,
// escaped characters, fenced snippets and headings. Never reparse model HTML.
export function layoutParagraphs(tree: Root, proposal: boolean, spanish: boolean) {
  const blocks = tree.children.flatMap<RootContent>(node => {
    if (node.type !== "paragraph") return [node];
    const rows: PhrasingContent[][] = [[]];
    for (const child of node.children) {
      if (child.type !== "text" || !child.value.includes("\n")) {
        rows[rows.length - 1].push(child);
        continue;
      }
      child.value.split(/\r?\n/).forEach((value, i) => {
        if (i) rows.push([]);
        if (value) rows[rows.length - 1].push({ type: "text", value });
      });
    }
    return rows.filter(row => row.length).map(children => ({ type: "paragraph", children }));
  });
  // The structured renderer emits cited facts first and the proposal last.
  // Never label a mixture of cited and uncited prose as a verified result.
  if (proposal) {
    const cited = (block: RootContent) => block.type === "paragraph" &&
      block.children.some(child => child.type === "emphasis" && child.data?.hProperties?.className === "answer-references");
    const first = blocks.findIndex(block => !cited(block));
    if (first > 0 && !blocks.slice(first).some(cited) && !blocks.some(b => b.type === "heading")) {
      const title = (value: string): RootContent => ({
        type: "heading", depth: 4, children: [{ type: "text", value }],
      });
      blocks.splice(first, 0, title(spanish ? "Propuesta" : "Proposal"));
      blocks.unshift(title(spanish ? "Según las fuentes" : "From the sources"));
    } else {
      blocks.unshift({ type: "heading", depth: 4, children: [{ type: "text", value: spanish ? "Propuesta técnica" : "Technical proposal" }] });
    }
  }
  tree.children = blocks;
}

// Only mark recognizable syntax. Keep amounts, prose, ordinary numbers and
// source ordinals untouched. Actual Markdown code already has its own nodes.
const identifiers = /(?<![\p{L}\d_$])(?:\$?[A-Z]{1,3}\$?\d{1,7}(?:\([^()\n]{1,36}\))?|[a-zA-Z_$][\w$]*(?:\.[\w$]+)*(?:\([^()\n]{0,64}\)|(?:\[\d+\])+)|[a-z][a-z0-9]*(?:[A-Z][a-z0-9]+)+|[a-z]\w*_[a-z]\w*)(?![\p{L}\d_$])/gu;
export function technicalText(text: string): PhrasingContent[] {
  const nodes: PhrasingContent[] = [];
  // Keep compact input → output checks together when a model puts an
  // entire series in one sentence. Don't split ordinary prose or code.
  const checks = /(?:^|\s)(Verificaciones|Comprobaciones|Checks|Verification|Test cases|Casos de prueba):[ \t]+([^\n]+)$/im.exec(text);
  if (checks) {
    const cases = checks[2].split(/;[ \t]+/);
    if (cases.length >= 2 && cases.every(item => /(?:->|→)/.test(item) && item.length <= 96)) {
      const before = text.slice(0, checks.index);
      if (before) nodes.push(...identifiersIn(before), { type: "text", value: "\n" });
      nodes.push({ type: "strong", children: [{ type: "text", value: checks[1] }] });
      for (const item of cases) nodes.push({ type: "text", value: "\n" }, ...identifiersIn(item));
      const after = text.slice(checks.index + checks[0].length);
      if (after) nodes.push(...identifiersIn(after));
      return nodes;
    }
  }
  return identifiersIn(text);
}

function identifiersIn(text: string): PhrasingContent[] {
  const nodes: PhrasingContent[] = [];
  let last = 0;
  for (const match of text.matchAll(identifiers)) {
    const start = match.index ?? 0;
    if (start > last) nodes.push({ type: "text", value: text.slice(last, start) });
    nodes.push({ type: "inlineCode", value: match[0] });
    last = start + match[0].length;
  }
  if (last < text.length) nodes.push({ type: "text", value: text.slice(last) });
  return nodes;
}
