import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { AnswerText } from "./AnswerText";

describe("citations inside a suggestion", () => {
  const citations = new Map([
    [6, { label: "Nota de permisos", open: () => {} }],
    [2, { label: "Acta de preparación", open: () => {} }],
  ]);

  it("uses the provider's source numbers, including grouped citations", () => {
    const markup = renderToStaticMarkup(createElement(AnswerText, { text: "Usa permisos [6, 2]. Desconocida [7].", citations }));
    expect(markup).toContain('aria-label="Nota de permisos" title="Nota de permisos">6</button>');
    expect(markup).toContain('aria-label="Acta de preparación" title="Acta de preparación">2</button>');
    expect(markup).toContain("Desconocida [7].");
    expect(markup).not.toContain('class="citations"');
  });

  it("links grouped references following inline code before a colon", () => {
    const text = "Con `x[2]` y `y` [6, 2]: resultado.";
    const markup = renderToStaticMarkup(createElement(AnswerText, { text, citations }));
    expect(markup).toContain("<code>x[2]</code>");
    expect(markup.match(/class="inline-citation"/g)).toHaveLength(2);
  });

  it("leaves code, escaped markers and provider links inert and keeps unplaced sources accessible", () => {
    const text = "Código `arr[6]`.\n\n\\[6].\n\n[2](https://example.invalid) y ![imagen](https://example.invalid)";
    const markup = renderToStaticMarkup(createElement(AnswerText, { text, citations }));
    expect(markup).toContain("<code>arr[6]</code>");
    expect(markup).toContain("[6].");
    expect(markup).not.toContain("inline-citation");
    expect(markup).not.toContain("https://");
    expect(markup).toContain(">6 · Nota de permisos</button>");
    expect(markup).toContain(">2 · Acta de preparación</button>");
  });
});

describe("technical answer layout", () => {
  const technical = { proposal: true, sources: [{ kind: "git" }] } as Pick<import("./api").Answer, "proposal" | "sources">;
  const citations = new Map([[2, { label: "Método", open: () => {} }]]);
  const render = (text: string) => renderToStaticMarkup(createElement(AnswerText, { text, citations, language: "es", answer: technical }));

  it("keeps historical soft breaks, cell references and citations separate from the proposed change", () => {
    const html = render("Para $C$5 con dx(2) se mantiene $C$5. [cite 2]\nPara C5 devuelve E5. [cite 2]\nComprobar el signo de dólar.\nVerificar ambas celdas.");
    expect(html.match(/<p>/g)).toHaveLength(4);
    expect(html).toContain("<code>$C$5</code>");
    expect(html).toContain("<code>dx(2)</code>");
    expect(html.match(/class=\"inline-citation\"/g)).toHaveLength(2);
    expect(html).toContain("<h4>Según las fuentes</h4>");
    expect(html).toMatch(/<h4>Propuesta<\/h4>\s*<p>Comprobar/);
  });

  it("leaves array indexing and citation-shaped source code literal", () => {
    const html = render("Lee items[2] y parseKey(). [cite 2]\n```ts\nconst next = items[2];\n  // [cite 2]\n```");
    expect(html.match(/class=\"inline-citation\"/g)).toHaveLength(1);
    expect(html).toContain("<code>items[2]</code>");
    expect(html).toContain("TypeScript");
    expect(html).toContain("Copiar código");
    expect(html).toContain("  <span class=\"syntax-comment\">// [cite 2]");
    expect(html).toContain("syntax-keyword");
  });

  it("separates short verification pairs without splitting a normal sentence at a semicolon", () => {
    const html = render("Regla [cite 2]\nMantén la fila; ajusta la columna. Verificaciones: C1 -> E1; $C1 -> $C1.");
    expect(html).toContain("<p>Mantén la fila; ajusta la columna.</p>");
    expect(html).toContain("<p><strong>Verificaciones</strong></p>");
    expect(html).toContain("<p><code>C1</code> -&gt; <code>E1</code></p>");
    expect(html).toContain("<p><code>$C1</code> -&gt; <code>$C1</code>.</p>");
  });

  it("keeps citations outside unformatted prose and preserves line breaks during streaming", () => {
    const html = renderToStaticMarkup(createElement(AnswerText, { text: "Primera línea\nSegunda línea [2]", citations }));
    expect(html).toContain("<p>Primera línea</p>");
    expect(html).toContain("<p>Segunda línea ");
    expect(html).not.toContain("<h4>");
    expect(html).toContain('aria-label="Método"');
  });

  it("protects standalone snippets missing a Markdown fence without changing their indentation", () => {
    const html = render("Ejemplo [cite 2]\nfunction read(a) {\n  return a[2];\n}\nNo muta la entrada.");
    expect(html).toContain("<code>function read(a) {\n  return a[2];\n}</code>");
    expect(html).toContain("<p>No muta la entrada.</p>");
    expect(html.match(/class=\"inline-citation\"/g)).toHaveLength(1);
  });

  it("preserves lists, literal HTML in a block and Markdown emphasis without adding links", () => {
    const html = render("**Notas**\n\n- texto\n- `items[2]`\n\n~~~html\n<script>alert('no')</script>\n~~~");
    expect(html).toContain("<strong>Notas</strong>");
    expect(html).toContain("<li><code>items[2]</code></li>");
    expect(html).not.toContain("<script>");
    expect(html).toContain("&lt;script&gt;");
    expect(html).not.toContain("inline-citation");
  });
});
