"""Independent offline probe for paired routines and bilingual requirements.

Cases share sources within a domain. Each code path has a type, two
functions and a second file. Note paths and headings omit the code name.
"""
import hashlib
import json
import tempfile
from pathlib import Path

from audit_requests import audit, capture, records
from prepare import FILES, ROOT, require

# Query topic, note topic, symbol, rule, input and expected output.
DOMAINS = (
    (
        ("calor", "heat", "kiln", "Limit heat to three units.", 5, 3),
        ("river", "río", "basin", "El río tiene un mínimo de dos.", 1, 2),
        ("viento", "wind", "gust", "Wind speed is rounded up.", 3.2, 4),
        ("ice", "hielo", "frost", "La masa de hielo se duplica.", 7, 14),
        ("lluvia", "rain", "shower", "Rain is measured in tenths.", 2, 20),
    ),
    (
        ("caballo", "horse", "stable", "A horse receives half the amount.", 8, 4),
        ("sheep", "oveja", "flock", "Cada oveja recibe tres unidades extra.", 4, 7),
        ("pez", "fish", "pond", "A fish requires nine units.", 7, 9),
        ("rabbit", "conejo", "hutch", "El conejo recibe el triple.", 2, 6),
        ("pájaro", "bird", "nest", "A bird requires at least six units.", 2, 6),
    ),
    (
        ("cuchara", "spoon", "ladle", "A spoon weighs exactly twelve units.", 3, 12),
        ("window", "ventana", "frame", "La ventana pesa cinco unidades.", 8, 5),
        ("hilo", "thread", "spool", "Allow seven units per thread.", 1, 7),
        ("stone", "piedra", "quarry", "La piedra pesa una unidad adicional.", 3, 4),
        ("sombrero", "hat", "brim", "Each hat needs four units.", 1, 4),
    ),
)


def domain(prefix, rows):
    files, cases = {}, []
    for i, (topic, word, symbol, rule, value, target) in enumerate(rows):
        path, note = f"lib/{symbol}.ts", f"manual/item{i}.md"
        conversion = f"return x.n + {i + 1};"
        entry = f"return {symbol}Read(x) - 1;"
        files["repo/" + path] = (
            f"type {symbol.title()} = {{ n: number }};\n"
            f"function {symbol}Read(x: {symbol.title()}) {{\n  {conversion}\n}}\n"
            f"export function {symbol}Value(x: {symbol.title()}) {{\n  {entry}\n}}\n"
        )
        files["notes/" + note] = f"# {word.title()}\n\n{rule}\n"
        files[f"repo/tests/extra{i}.ts"] = f"export const {symbol}Version = {i};\n"
        files[f"notes/other/history{i}.md"] = f"# Archive\n\n{symbol}Version was {i} in spring.\n"
        sources = [{"path": path, "contains": line} for line in (conversion, entry)]
        es = i % 2 == 0
        for trace in (False, True):
            kind = "solution" if i < 3 else ("code" if trace else "contrast")
            if trace:
                question = (f"¿Qué devuelve {symbol}Value con n igual a {value} y por qué?" if not es else
                            f"What does {symbol}Value return for n equal to {value}, and why?")
                if kind == "solution":
                    question += (" ¿Cómo evitarías desbordamientos?" if not es else
                                 " How would you prevent overflow?")
            else:
                question = (f"¿Coincide {symbol}Value con la regla sobre {topic} para n igual a {value}?" if es else
                            f"Does {symbol}Value follow the approved rule for {topic} when n equals {value}?")
                if kind == "solution":
                    question += " ¿Cómo lo corregirías?" if es else " How would you fix it?"
            refs = sources if trace else sources + [{"path": note, "contains": rule}]
            cases.append(dict(id=f"{prefix}{len(cases) + 1:02d}", kind=kind, question=question,
                              expected=f"current {value + i}" + ("" if trace else f", required {target}"),
                              sources=refs))
    # Alternate languages by swapping the two cases for English topics.
    for i in (2, 6):
        cases[i], cases[i + 1] = cases[i + 1], cases[i]
    for i, case in enumerate(cases, 1):
        case["id"] = f"{prefix}{i:02d}"
    return dict(files=files, cases=cases)


def run():
    with tempfile.TemporaryDirectory(prefix="retrieval_", dir=ROOT) as folder:
        root = Path(folder)
        for letter, spec in zip("abc", DOMAINS):
            bank = domain(letter.upper(), spec)
            (root / f"{letter}.json").write_text(json.dumps(bank, ensure_ascii=False))
        (root / "rubrica.md").write_text("Local retrieval only. No scoring of generated answers.\n")
        (root / "SHA256SUMS").write_text("".join(
            f"{hashlib.sha256((root / name).read_bytes()).hexdigest()}  {name}\n" for name in FILES
        ))
        lines = capture(root.name)
        rows = audit(root.name, lines)
        complete = sum(bool(r["depth"]) for r in rows.values())
        sent = sum(r["sent"] for r in rows.values())
        unrelated = sum(
            "other/history" in json.loads(body)["contents"][0]["parts"][0]["text"]
            for body in records(lines, "synthetic_body").values()
        )
        print(f"complete {complete}/30, sent {sent}/75, with archive distractor {unrelated}/30")
        require(len(rows) == 30 and complete == 30 and sent == 75, "incomplete capture")
        require(unrelated == 0, "archive distractor reached the model")


if __name__ == "__main__":
    run()
