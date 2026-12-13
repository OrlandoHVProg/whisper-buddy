#!/usr/bin/env python3
"""Exercise WhisperBuddy's original PDFKit/Vision and SQLite paths without a provider."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import re
import statistics
import subprocess
import tempfile
import unicodedata


def norm(s):
    # Ignore line wrapping and accents. Do not ignore numbers, units or signs.
    t = unicodedata.normalize("NFKD", s.casefold())
    return " ".join("".join(c for c in t if not unicodedata.combining(c)).split())


def validate(data):
    pages = {}
    for doc in data["documents"]:
        name = doc["name"]
        assert Path(name).name == name and name.lower().endswith(".pdf") and name not in pages
        pages[name] = doc["pages"]
    assert len({c["id"] for c in data["cases"]}) == len(data["cases"])
    for case in data["cases"]:
        for target in case["expected"]:
            p = target["page"]
            assert p >= 1 and target["text"]
            assert norm(target["text"]) in norm(pages[target["name"]][p-1]), case["id"]


def draw(path, doc, columns, images=None, footer=False):
    from reportlab.pdfgen.canvas import Canvas
    from reportlab.lib.utils import simpleSplit
    from reportlab.lib.pagesizes import A4
    width, height = A4
    pdf = Canvas(str(path), pagesize=A4, invariant=True, pageCompression=1)
    pdf.setAuthor("WhisperBuddy QA")
    pdf.setTitle(doc["name"][:-4])
    for n, text in enumerate(doc["pages"], 1):
        if images:
            pdf.drawImage(str(images[n-1]), 0, 0, width, height)
            if footer:
                pdf.setFont("Helvetica", 9)
                pdf.drawRightString(width-34, 15, f"{n}")
            pdf.showPage()
            continue
        pdf.setFillColorRGB(.05, .23, .28)
        pdf.rect(0, height-54, width, 54, fill=1, stroke=0)
        pdf.setFillColorRGB(1, 1, 1)
        pdf.setFont("Helvetica-Bold", 13)
        pdf.drawString(34, height-33, doc["name"][:-4].replace("_", " "))
        pdf.setFont("Helvetica", 9)
        pdf.drawRightString(width-34, height-33, f"WHISPERBUDDY   /   QA     {n:02}")
        blocks = [t.strip() for t in text.splitlines() if t.strip()]
        groups = [blocks]
        if columns and len(blocks) == 1:
            # A single paragraph has no explicit column break. Keep
            # whole sentences together when laying out the same text.
            blocks = re.split(r"(?<=[.!?])\s+", blocks[0])
        if columns and len(blocks) > 1:
            cut = min(range(1, len(blocks)), key=lambda k: abs(sum(map(len,blocks[:k]))-sum(map(len,blocks[k:]))))
            groups = [blocks[:cut], blocks[cut:]]
        w = (width-68-26*(len(groups)-1))/len(groups)
        for size in (12, 11, 10, 9, 8):
            def lines(block):
                return simpleSplit(block, "Helvetica", size, w)
            if all(sum(len(lines(b))*size*1.35+9 for b in g) <= height-114 for g in groups):
                break
        else:
            raise ValueError(f"{path.name} page {n} is too long")
        for col, group in enumerate(groups):
            x = 34+col*(w+26)
            y = height-87
            for block in group:
                pdf.setFillColorRGB(.08,.14,.21)
                pdf.setFont("Helvetica", size)
                for line in lines(block):
                    pdf.drawString(x, y, line)
                    y -= size*1.35
                y -= 9
        pdf.showPage()
    pdf.save()


def generate(src, target, layouts):
    data = json.loads(src.read_text(encoding="utf-8"))
    validate(data)
    for layout in layouts:
        out = target/layout
        out.mkdir(parents=True, exist_ok=False)
        (out/"set.json").write_bytes(src.read_bytes())
        for doc in data["documents"]:
            path = out/doc["name"]
            with tempfile.TemporaryDirectory() as temp:
                tmp = Path(temp)
                if layout in ("text","columns"):
                    draw(path, doc, layout=="columns")
                else:
                    draw(tmp/"base.pdf", doc, False)
                    subprocess.run(["pdftoppm","-r","168","-png",str(tmp/"base.pdf"),str(tmp/"p")],check=True)
                    images = sorted(tmp.glob("p-*.png"))
                    assert len(images)==len(doc["pages"])
                    draw(path, doc, False, images, layout=="hybrid")
        print(layout, hashlib.sha256((out/"set.json").read_bytes()).hexdigest())


def score(directory, output):
    data = json.loads((directory/"set.json").read_text(encoding="utf-8"))
    validate(data)
    cases = {case["id"]:case for case in data["cases"]}
    pages, results = {}, []
    for line in output.splitlines():
        if line.startswith("WB_PAGES "):
            d = json.loads(line[9:])
            for page in d["pages"]:
                pages[d["file"],page["page"]] = page
        if line.startswith("WB_CASE "):
            r = json.loads(line[8:])
            case = cases[r["id"]]
            expected = case["expected"]
            ranks, exact, extracted = [], [], []
            for t in expected:
                key = (t["name"],t["page"])
                extracted.append(norm(t["text"]) in norm(pages[key]["text"]))
                ranks.append(next((i for i,h in enumerate(r["hits"],1) if (h["name"],h["page"])==key),None))
                exact.append(bool(ranks[-1] and norm(t["text"]) in norm(r["hits"][ranks[-1]-1]["text"])))
            results.append(dict(id=r["id"], focus=r["focused"], us=r["us"], kind=case["kind"],
                                lang=case["lang"], targets=len(expected), rank=ranks, excerpts=sum(exact),
                                read=sum(extracted), pages=bool(expected) and all(ranks),
                                complete=bool(expected) and all(exact), count=len(r["hits"])))
    assert {(r["id"],r["focus"]) for r in results} == {(k,b) for k in cases for b in (True,False)}
    assert len(results)==2*len(cases)
    assert len(pages)==sum(len(d["pages"]) for d in data["documents"])
    print("OCR",sum(p["ocr"] for p in pages.values()),"/",len(pages))
    for focused in (False,True):
        records = [r for r in results if r["focus"]==focused]
        positive = [r for r in records if r["targets"]]
        negative = [r for r in records if not r["targets"]]
        def total(key):
            return sum(r[key] for r in positive)
        times = sorted(r["us"] for r in records)
        print("selected" if focused else "manual", "read",total("read"),"/",total("targets"),
              "pages",total("pages"),"complete",total("complete"),"/",len(positive),
              "anchors",total("excerpts"),"empty",sum(not r["count"] for r in negative),"/",len(negative),
              "us median",statistics.median(times),"p95",times[math.ceil(.95*len(times))-1])
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory",type=Path)
    parser.add_argument("--generate",type=Path,help="frozen JSON set")
    parser.add_argument("--layouts",nargs="+",default=["text","columns","scan","hybrid"],choices=["text","columns","scan","hybrid"])
    parser.add_argument("--binary",type=Path,help="compiled Rust library test executable")
    parser.add_argument("--label",default="result")
    args = parser.parse_args()
    if not (args.binary or args.generate):
        parser.error("provide --generate, --binary, or both")
    if args.label == "set" or not re.fullmatch(r"[a-z0-9_-]+", args.label):
        parser.error("invalid or reserved output label")
    base = args.directory.resolve()
    if args.generate:
        generate(args.generate,base,args.layouts)
    if args.binary:
        for layout in args.layouts:
            directory = base/layout
            print(layout,flush=True)
            out = subprocess.run([str(args.binary.resolve()),"pdf_interview_benchmark","--ignored","--nocapture"],
                                 env=dict(os.environ,WB_PDF_FIXTURES=str(directory)),stdout=subprocess.PIPE,text=True,check=True)
            (directory/(args.label+".txt")).write_text(out.stdout)
            rows=score(directory,out.stdout)
            (directory/(args.label+".json")).write_text(json.dumps(rows,ensure_ascii=False,indent=2))


if __name__=="__main__":
    main()
