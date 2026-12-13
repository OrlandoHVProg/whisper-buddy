# PDF regression cases for 0.1.51

Follow the [parent setup](../README.md) to set `QA`, `OUT` and `BIN`. From the repository root, use a fresh output folder. Keep the fixture files out of the meeting and all indexed folders.

```bash
(cd "$QA/regression51" && shasum -a 256 -c SHA256SUMS)
for set in held53 held54 held55 direct53 direct54 direct55 alpha beta gamma; do
  layouts="text hybrid"
  case "$set" in
    held*|direct*) layouts="text hybrid columns scan" ;;
  esac
  "$OUT/py/bin/python" "$QA/run.py" "$OUT/$set" --generate "$QA/regression51/$set.json" --binary "$BIN" --label current --layouts $layouts
done
```

Run the loop in Bash. To compare two binaries, reuse the generated PDFs, remove `--generate "$QA/regression51/$set.json"` and change the label and executable. Expect OCR variation across macOS versions.

The first group has 96 questions. Each numbered pair shares four fictional documents. The second group adds 84 independent questions. Each group was frozen before scoring. The English and Spanish questions cover 60 cross-document comparisons, 60 unsupported questions and 60 direct controls. Score the manual route once. Check selected turns separately. A positive requires the entire expected phrase on the correct page in the retrieved excerpts for every target. An unsupported question passes only when no PDF passages are returned.

[Paired results](results.csv) include both routes. A gain or loss counts a change in a binary outcome. The [summary](summary.csv) separates both new groups combined from the 52 historical sets. The historical replay uses the same documents as the previous evaluation. All these cases are now regression tests. Reserve new documents and questions for any future claims about generalization.
