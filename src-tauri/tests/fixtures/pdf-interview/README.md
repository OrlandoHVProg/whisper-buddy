# Interview PDF fixtures

[Resultados y metodología en español](../../../../docs/pdf-retrieval.md) · [English results and methodology](../../../../docs/pdf-retrieval.en.md)

Use macOS on Apple Silicon and the [development setup](../../../../docs/DEVELOPMENT.en.md). Install Poppler for `pdftoppm` and ReportLab for Python 3. The runner generates only synthetic documents in a fresh directory. It uses the app's macOS import command, creates an isolated in-memory meeting and applies session-specific PDF permission checks. The current implementation uses the bundled E5 encoder. No provider API key, audio capture, app launch or network access is needed after staging the dependencies.

From the repository root, build the test executable and use the exact path printed by Cargo. The example uses an isolated Python environment.

```sh
QA=src-tauri/tests/fixtures/pdf-interview
(cd "$QA" && shasum -a 256 -c SHA256SUMS)
OUT="$(mktemp -d)"
python3 -m venv "$OUT/py"
"$OUT/py/bin/python" -m pip install reportlab
source scripts/macos-env.sh
node scripts/fetch-onnxruntime.mjs
export MACOSX_DEPLOYMENT_TARGET=14.2
(cd src-tauri && cargo test --locked --lib --no-run)
```

Set `BIN` to the absolute path of the library test executable from the preceding command, usually under `src-tauri/target/debug/deps`.

```sh
for data in blind transfer check holdout independent reserve final confirm exam; do
  "$OUT/py/bin/python" "$QA/run.py" "$OUT/$data" \
    --generate "$QA/$data.json" --binary "$BIN" --label current
done
```

For subsequent runs, keep the exact generated files, omit `--generate` and use a new label. The optional `--layouts text columns scan hybrid` flag selects layouts. Each directory contains the test manifest, generated PDFs, extracted text and result records. Use only these synthetic files. Never attach the manifest, questions, expected phrases or result files to a meeting. Keep all output outside any indexed folder.

Each measurement in [cases.csv](cases.csv) reports expected phrase count, full-page extraction, matching physical pages, excerpts containing the required phrases, number of PDF passages returned and retrieval time in microseconds. The complete flag is blank when evidence is intentionally absent. [results.csv](results.csv) reports medians and nearest-rank p95 in milliseconds. Errors, page mismatches or omissions prevent full credit. These published prompts are regression controls for future runs. Use independent questions to estimate generalization.

The extended [results](comparisons.csv) and [per-question measurements](comparisons-cases.csv) retain the original schema. The `new` rows cover the last six sets, and `cross` includes cases with multiple required phrases plus all missing facts. The first 66 questions reuse the original `b340614` measurements. Intermediate revisions report their first attempts at one set each. Only `exam` remained unseen through the last revision. It uses the same documents as `reserve` with ten different questions. A missing-fact case passes the strict search criterion only if zero PDF passages are returned. The semantic rubrics are for separate human review of answers. Search timings use a debug test executable and can vary with other workloads.
