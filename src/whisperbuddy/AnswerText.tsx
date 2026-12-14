import { type ReactNode } from "react";
import ReactMarkdown from "react-markdown";
import type { Root, RootContent, PhrasingContent } from "mdast";
import { AnswerCode } from "./AnswerCode";
import { layoutParagraphs, protectSnippets, technicalText } from "./answerLayout";
import type { Answer } from "./api";

type Citation = { label: string; open: () => void };
const citationGroup = /\[(?:cite\s+)?(\d+(?:\s*,\s*\d+)*)\]/gi;

/** Leave code, escaped numeric text and links from the provider as ordinary content. */
function markCitations(citations: ReadonlyMap<number, Citation>, found: Set<number>, technical: boolean, proposal: boolean, spanish: boolean) {
  return (tree: Root, file: { value: unknown }) => {
    const raw = String(file.value);
    function walk(node: Root | RootContent) {
      if (!("children" in node) || node.type === "link" || node.type === "linkReference") return;
      const parent: { children: RootContent[] } = node;
      parent.children = parent.children.flatMap<RootContent>((child) => {
        if (child.type !== "text") {
          walk(child);
          return [child];
        }
        const { position, value } = child;
        if (position && raw.slice(position.start.offset, position.end.offset).includes("\\[")) return [child];
        const parts: PhrasingContent[] = [];
        let last = 0;
        const addText = (text: string) => {
          if (technical) parts.push(...technicalText(text));
          else if (text) parts.push({ type: "text", value: text });
        };
        for (const match of value.matchAll(citationGroup)) {
          const index = match.index ?? 0;
          if (value[index + match[0].length] === "(" || value[index - 1] === "!") continue;
          if (technical && /[\w$\]]/.test(value[index - 1] ?? "") && !/^\[cite/i.test(match[0])) continue;
          if (!match[1].split(",").some((number) => citations.has(Number(number)))) continue;
          addText(value.slice(last, index));
          const group: PhrasingContent[] = [{ type: "text", value: "[" }];
          match[1].split(/(\s*,\s*)/).forEach((part, partIndex) => {
            const number = Number(part);
            if (partIndex % 2 !== 0 || !citations.has(number)) group.push({ type: "text", value: part });
            else {
              found.add(number);
              group.push({ type: "link", url: "#", data: { hProperties: { "data-wb-citation": number } }, children: [{ type: "text", value: part }] });
            }
          });
          group.push({ type: "text", value: "]" });
          parts.push({ type: "emphasis", data: { hName: "span", hProperties: { className: "answer-references" } }, children: group });
          last = index + match[0].length;
        }
        if (!parts.length && !technical) return [child];
        addText(value.slice(last));
        return parts;
      });
    }
    walk(tree);
    layoutParagraphs(tree, proposal, spanish);
  };
}

interface Props {
  text: string;
  citations: ReadonlyMap<number, Citation>;
  fallback?: ReactNode;
  answer?: Pick<Answer, "sources" | "proposal">;
  language?: "es" | "en";
}

export function AnswerText({ text, citations, fallback, answer, language }: Props) {
  const found = new Set<number>();
  const technical = !!answer?.sources.some(source => source.kind === "git");
  const spanish = language === "es";
  const rendered = ReactMarkdown({
    children: protectSnippets(text),
    skipHtml: true,
    disallowedElements: ["img"],
    remarkPlugins: [() => markCitations(citations, found, technical, technical && !!answer?.proposal, spanish)],
    components: {
      pre: ({ node, children }) => {
        const inner = node?.children[0];
        if (inner?.type !== "element" || inner.tagName !== "code") return <pre>{children}</pre>;
        const code = inner.children.map(child => child.type === "text" ? child.value : "").join("").replace(/\n$/, "");
        const lang = String(inner.properties.className ?? "").match(/^language-([\w+#.-]{1,24})$/)?.[1];
        return <AnswerCode code={code} language={lang} spanish={spanish} />;
      },
      a: ({ node, children }) => {
        const citation = citations.get(Number(node?.properties["data-wb-citation"]));
        return citation ? <button className="inline-citation" type="button" aria-label={citation.label} title={citation.label} onClick={citation.open}>{children}</button> : <>{children}</>;
      },
    },
  });
  const unplaced = [...citations.entries()].filter(([number]) => !found.has(number));
  return <>{rendered}{(unplaced.length > 0 || fallback) && <div className="citations">
    {unplaced.map(([number, citation]) => <button key={number} type="button" onClick={citation.open}>{number} · {citation.label}</button>)}
    {fallback}
  </div>}</>;
}
