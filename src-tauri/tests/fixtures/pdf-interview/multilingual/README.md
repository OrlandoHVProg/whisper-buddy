# Cross-language interview retrieval

These synthetic files exercise the macOS PDFKit, Vision, SQLite and local ranking paths. No private document, provider call or recorded interview is needed. Use the [parent setup](../README.md) to stage ONNX Runtime and the pinned model and build the library tests.

Each blind file is a set of ten questions. Five require passages in different languages. The other five ask for information missing from the documents. The files `o.json` and `p.json` reuse the documents from `exam.json` and `confirm.json` with new questions. The other single-character sets use new documents. The last four sets use new questions with previously seen documents. Sets aa, bb, cc and dd reused the documents from 3, n, 4 and f respectively. The pairs were drawn using the preceding revision as the random seed. The authors saw only the documents. No question was repeated verbatim. Similar topics and wording can recur. `control.json` checks ten answerable lookups. `dev.json` is a separate development set with paired lookups. Neither counts toward the blind score.

Run from the root using the same `QA`, `OUT` and `BIN` variables as the parent guide.

```sh
(cd "$QA/multilingual" && shasum -a 256 -c SHA256SUMS)
for spec in "$QA"/multilingual/*.json; do
  key="$(basename "$spec" .json)"
  "$OUT/py/bin/python" "$QA/run.py" "$OUT/multilingual/$key" \
    --generate "$spec" --binary "$BIN" --label current
done
"$BIN" interview_encoder_cross_language --ignored
"$BIN" a_translation_without_keyword_overlap --ignored
```

The original runner is unchanged. Set `--layouts text` for the primary test. Each question must match all literal evidence strings in the cited files and physical pages, or return zero PDF passages if there is no answer. A selected turn repeats a typed question and is reported separately. An explicit denial has evidence. Page retrieval does not evaluate the provider's final answer.

[first-pass.csv](first-pass.csv) records the first text run per cohort and the baseline on the same fixtures, including file hashes and separate focus results. The historical total combines different revisions. This is a sequence of checks during development, subject to repeated testing. Replaying a published set is a regression test. Keep new questions separate and freeze both the input files and the executable before scoring. See the [Spanish report](../../../../../docs/pdf-retrieval.md) or [English report](../../../../../docs/pdf-retrieval.en.md) for limitations and the combined results of the final revision.
