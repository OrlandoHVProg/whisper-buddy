"""Rebuild the local EN/ES lookup from the two pinned nltk_data corpora.

Usage: python3 scripts/build-bilingual-terms.py <directory containing both zips>
No network access, trained weights, query logs or benchmark inputs.
"""
import argparse
from collections import defaultdict
import hashlib
from pathlib import Path
import unicodedata
import zipfile

OUTPUT = Path(__file__).resolve().parents[1] / "src-tauri/src/whisperbuddy/local_context"
# https://raw.githubusercontent.com/nltk/nltk_data/gh-pages/packages/corpora/
ARCHIVES = {
    "omw-1.4.zip": "3b941e664852f3297b6040236626065796a2aaf7d7f9eec8779a3beaa1096c2d",
    "wordnet.zip": "cbda5ea6eef7f36a97a43d4a75f85e07fccbb4f23657d27b4ccbc93e2646ab59",
}


def corpus(directory, name):
    path = directory / name
    if hashlib.sha256(path.read_bytes()).hexdigest() != ARCHIVES[name]:
        raise ValueError(f"{name} checksum mismatch")
    return zipfile.ZipFile(path)


def fold(word):
    return "".join(c for c in unicodedata.normalize("NFD", word.lower())
                   if not unicodedata.combining(c))


def build(directory):
    spanish = defaultdict(set)
    terms = defaultdict(set)
    with corpus(directory, "omw-1.4.zip") as omw:
        notice = omw.read("omw-1.4/mcr/LICENSE").decode()
        for row in omw.read("omw-1.4/mcr/wn-data-spa.tab").decode().splitlines():
            parts = row.split("\t")
            if len(parts) == 3 and parts[1] == "lemma" and parts[2].isalpha():
                word = fold(parts[2])
                if len(word) >= 3 and word.isascii():
                    spanish[parts[0]].add(word)
    with corpus(directory, "wordnet.zip") as wn:
        notice += "\n" + wn.read("wordnet/LICENSE").decode()
        for pos in ("noun", "verb", "adj", "adv"):
            for line in wn.read("wordnet/data." + pos).decode().splitlines():
                if not line or not line[0].isdigit():
                    continue
                row = line.split(" |")[0].split()
                translations = spanish.get(row[0] + "-" + pos[0])
                if translations:
                    for word in row[4:4 + 2 * int(row[3], 16):2]:
                        if len(word) >= 3 and word.isalpha() and word.isascii() and word.islower():
                            for other in translations - {word}:
                                terms[word].add(other)
                                terms[other].add(word)

    # Embed attribution with the lexicon in the binary as well as in source.
    header = """WhisperBuddy EN/ES word lookup. Adapted from single-word lemmas linked by synset.
Princeton WordNet 3.0 and Open Multilingual Wordnet 1.4, Spanish (MCR 3.0).
Aitor Gonzalez-Agirre, Egoitz Laparra and German Rigau (2012).
Multilingual Central Repository version 3.0: upgrading a very large lexical knowledge base.
https://omwn.org/omw1.html and https://wordnet.princeton.edu/
Lowercased, accent folded, filtered and symmetrised. See scripts/build-bilingual-terms.py.
"""
    notices = "\n".join(line.rstrip() for line in (header + notice).expandtabs().splitlines())
    license_file = Path(__file__).resolve().parents[1] / "docs/licenses/NOTICE-WordNet.txt"
    license_file.write_text(notices.rstrip() + "\n", encoding="utf-8")
    data = "".join(f"{key} {' '.join(sorted(values))}\n" for key, values in sorted(terms.items()))
    (OUTPUT / "bilingual.txt").write_text(notices.rstrip() + "\n---\n" + data, encoding="utf-8")
    print(len(terms), "keys,", sum(map(len, terms.values())) // 2, "undirected pairs")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    build(parser.parse_args().directory)
