import { useEffect, useMemo, useState, type ReactNode } from "react";
import { Check, Copy } from "lucide-react";
import "./answerCode.css";

const languages = new Map([
  ["ts", "TypeScript"], ["typescript", "TypeScript"], ["tsx", "TSX"],
  ["js", "JavaScript"], ["javascript", "JavaScript"], ["jsx", "JSX"],
  ["py", "Python"], ["python", "Python"], ["rs", "Rust"], ["rust", "Rust"],
]);

// Keep the original text as React children. Even an unclosed string or a
// partial streamed block must remain selectable without interpreting HTML.
function highlight(code: string, language?: string): ReactNode {
  if (!language || code.length > 24000) return code;
  const tokens = language === "Python"
    ? /#[^\n]*|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|\b(?:and|as|async|await|break|class|continue|def|elif|else|except|False|for|from|if|import|in|is|lambda|None|not|or|pass|raise|return|True|try|while|with|yield)\b/g
    : /\/\/[^\n]*|\/\*[\s\S]*?(?:\*\/|$)|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|`(?:\\.|[^`\\])*`|\b(?:as|async|await|break|case|class|const|continue|default|else|enum|export|false|fn|for|from|function|if|impl|import|in|interface|let|match|mod|mut|new|null|of|pub|return|self|struct|switch|throw|trait|true|try|type|undefined|use|var|while)\b/g;
  const parts: ReactNode[] = [];
  let end = 0;
  for (const match of code.matchAll(tokens)) {
    const start = match.index!;
    const token = match[0];
    const kind = /^[#/]/.test(token) ? "comment" : /^["'`]/.test(token) ? "string" : "keyword";
    parts.push(code.slice(end, start), <span key={start} className={`syntax-${kind}`}>{token}</span>);
    end = start + token.length;
  }
  parts.push(code.slice(end));
  return parts;
}

export function AnswerCode({ code, language, spanish }: { code: string; language?: string; spanish: boolean }) {
  const name = languages.get(language?.toLowerCase() ?? "");
  const label = name ?? (language && /^[\w+#.-]{1,24}$/.test(language) ? language : spanish ? "Código" : "Code");
  const content = useMemo(() => highlight(code, name), [code, name]);
  const [copied, setCopied] = useState<boolean>();
  useEffect(() => {
    if (copied === undefined) return;
    const timer = window.setTimeout(() => setCopied(undefined), 2500);
    return () => window.clearTimeout(timer);
  }, [copied]);
  async function copy() {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
    } catch {
      setCopied(false);
    }
  }
  const Icon = copied ? Check : Copy;
  return <figure className="answer-code">
    <figcaption>
      <span>{label}</span>
      <button type="button" onClick={copy} aria-label={spanish ? "Copiar código" : "Copy code"}>
        <Icon size={14} aria-hidden="true" />
        <span role="status">{copied === undefined ? (spanish ? "Copiar código" : "Copy code")
          : copied ? (spanish ? "Copiado" : "Copied") : (spanish ? "No se pudo copiar" : "Copy failed")}</span>
      </button>
    </figcaption>
    <pre tabIndex={0} aria-label={label}><code>{content}</code></pre>
  </figure>;
}
