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
import { createElement } from "react";
