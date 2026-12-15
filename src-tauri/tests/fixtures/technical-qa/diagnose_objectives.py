#!/usr/bin/env python3
"""Offline sensitivity study. Inspect requests only, never ask or grade a model."""

import argparse
from collections import Counter
import csv
import hashlib
import json
from pathlib import Path
import sys
import tempfile

from audit_requests import audit, capture, records
from prepare import FILES, ROOT, require


# Each domain has four implementation requests, two measurements and four
# controls. Some ordinary nouns in the questions also name other functions.
DOMAINS = (
    ("arco playa huella vuelta", "gasto", "lote", "total", "roll", "fondo", "rate"),
    ("senda pendiente plaza tasas", "carga", "tramo", "saldo", "balance", "tanda", "bill"),
    ("borde tarea luz linea", "abono", "fibra", "limite", "limit", "malla", "fill"),
)
VARIANTS = ("natural", "explicit", "quoted")
MODELS = ("gemini-3.1-flash-lite", "gemini-3.5-flash-lite")


def domain(prefix, spec, variant):
    names, metric, measure, other_es, other_en, compare_es, compare_en = spec
    files, cases = {}, []

    def add(name, kind, question, expression, rule, objective):
        path, note = f"src/{name}.ts", f"rules/{name}.md"
        files["repo/" + path] = (
            f"export function {name}(xs:number[]){{\n  return {expression};\n}}\n"
        )
        files["notes/" + note] = f"# {name} · Approved\n\n{rule}\n"
        refs = [{"path": path, "contains": expression}]
        if kind != "code":
            refs.append({"path": note, "contains": rule})
        cases.append(dict(id=f"{prefix}{len(cases) + 1:02d}", kind=kind, question=question,
                          expected=objective, sources=refs))

    a, b, c, d = names.split()
    verbs = ("Aplica", "Apply", "Cumple", "Follow") if variant == "natural" else (
        "Implementa", "Implement", "Implementa", "Implement"
    )
    one_pass = "una pasada" if variant == "quoted" else "una sola pasada"
    questions = (
        f"¿Qué calcula {a} para [2,-4,9] y []? {verbs[0]} la regla en {one_pass} y comprueba los resultados.",
        f"What does {b} produce for [5,-4,2] and []? {verbs[1]} the rule in a single pass and verify both answers.",
        f"¿Qué devuelve {c} para [1,3,7] y []? {verbs[2]} la norma en tiempo lineal y verifica las dos salidas.",
        f"What does {d} return for [1,2,-1] and []? {verbs[3]} the agreement in linear time and check the outputs.",
    )
    for name, question in zip(names.split(), questions):
        add(name, "solution", question, "xs.length",
            "Count the positive elements. Empty input counts as zero.", "patch")

    def symbol(name):
        return {"natural": name, "explicit": name + ".ts", "quoted": f"`{name}`"}[variant]

    for name, other, question in (
        (metric, other_es, f"¿Sabemos la tasa real de julio de 2026? Explica {symbol(metric)} y diseña "
         f"una medición reproducible con registros, incluyendo la fecha y el caso de {other_es} vacío."),
        (measure, other_en, f"Can we know the actual rate for June 2026? Explain {symbol(measure)} and "
         f"specify a reproducible procedure using records, including the case of an empty {other_en}."),
    ):
        add(name, "solution", question, "xs.reduce((a,b)=>a+b,0)",
            "Percentage of positive readings in the calendar month of arrival UTC. "
            f"No result if the {other} is empty.", "measure")

    for name, question in (
        (other_es, f"¿Qué valor devuelve {other_es} para [1,2,7] y []? Explica el código sin cambiarlo."),
        (other_en, f"Trace {other_en} for [2,3,4] and []. Explain the existing behavior."),
    ):
        add(name, "code", question, "xs.slice(1).length",
            "The stored sequence includes a header.", "trace")
    for name, question in (
        (compare_es, f"¿Cómo se compara {compare_es} con la norma para [1,4,8] y []? Aplica la regla a estas entradas."),
        (compare_en, f"Compare {compare_en} to policy on [3,0,9] and []. Apply the rule to these examples."),
    ):
        add(name, "contrast", question, "xs.length", "Return two points per record.", "trace")
    return dict(files=files, cases=cases)


def freeze(root, variant):
    cases = {}
    for letter, spec in zip("abc", DOMAINS):
        bank = domain(letter.upper(), spec, variant)
        cases.update((case["id"], case) for case in bank["cases"])
        (root / f"{letter}.json").write_text(json.dumps(bank, ensure_ascii=False), encoding="utf-8")
    (root / "rubrica.md").write_text("Routing and source selection only. No model calls.\n")
    (root / "SHA256SUMS").write_text("".join(
        f"{hashlib.sha256((root / name).read_bytes()).hexdigest()}  {name}\n" for name in FILES
    ))
    return cases


def inspect_variant(root, cases, variant, model):
    lines = capture(root.name, model=model)
    audited = audit(root.name, lines)
    bodies = records(lines, "synthetic_body")
    for key, case in cases.items():
        row = audited[f"{root.name}/{key}"]
        body = json.loads(bodies[key])
        context = json.loads(body["contents"][0]["parts"][0]["text"])
        instructions = body["systemInstruction"]["parts"][0]["text"]
        by_id = {src["cite"]: src["file"]["path"] for src in context["sources"]}
        guide = context.get("guide", {})

        def paths(field):
            return "|".join(by_id[i] for i in guide.get(field, []))

        require(row["task"] in {"measure", "tests", "patch", "trace"},
                "unknown template, review the audit markers")
        yield dict(model=model, variant=variant, case=key, expected=case["expected"],
                   task=row["task"], required=row["anchors"], sent=row["sent"],
                   requested_file=case["sources"][0]["path"], named_code=paths("named_code"),
                   check_policy=paths("check_policy"),
                   bound=int("Justify the requested time bound" in instructions),
                   one_pass=int("one loop" in instructions),
                   question=case["question"])


def check_contract(rows):
    for row in rows:
        key = f"{row['model']}/{row['variant']}/{row['case']}"
        require(row["expected"] == row["task"], f"{key}: changed task")
        require(row["requested_file"] == row["named_code"], f"{key}: wrong entry")
        require(row["sent"] == row["required"], f"{key}: missing evidence")
        require(row["bound"] == int(row["expected"] == "patch"), f"{key}: time bound")
        single = any(w in row["question"] for w in ("pasada", "single pass"))
        require(row["one_pass"] == int(single), f"{key}: traversal constraint")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail if any task, entry, bound or source changes")
    args = parser.parse_args()
    writer = None
    for variant in VARIANTS:
        # The Rust harness only opens a named synthetic suite under this root.
        # Avoid concurrent runs of the general audit while this folder exists.
        with tempfile.TemporaryDirectory(prefix="phrasing", dir=ROOT) as folder:
            root = Path(folder)
            cases = freeze(root, variant)
            for model in MODELS:
                rows = list(inspect_variant(root, cases, variant, model))
                require(len(rows) == 30, "incomplete probe")
                if writer is None:
                    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
                    writer.writeheader()
                if args.check:
                    check_contract(rows)
                writer.writerows(rows)
                metrics = [r for r in rows if r["expected"] == "measure"]
                print(model, variant, Counter(r["task"] for r in rows),
                      "named metrics", sum(r["requested_file"] == r["named_code"] for r in metrics),
                      "of", len(metrics), file=sys.stderr)


if __name__ == "__main__":
    main()
