# Cross-language interview PDF evaluation

[Informe en español](../../../../../docs/pdf-retrieval.md) · [English report](../../../../../docs/pdf-retrieval.en.md)

Each set contains four synthetic, two-page documents. Independent authors wrote the questions and keys without inspecting the implementation or earlier sets. Each evaluation block uses a fixed binary and three fresh sets. One additional set was scored separately on the final build. The implementer received hashes and aggregate counts, without reading the questions. The scoring function is the same one used for earlier runs. A comparison requires every reference string in the returned excerpts from its exact file and physical page. An absent fact requires zero PDF excerpts.

Each set includes ten comparisons requiring evidence across languages, ten absent facts and four additional single-page lookups. The four lookups test for excessive abstention. They are reported separately. Both languages have equal representation. A group passes with at least 16 of 20 in **each** set and at least 24 of 30 per category across the three sets. The primary metric uses typed questions on text PDFs. Selected turns and other layouts reuse the same questions. Do not pool those repeats. Times include local retrieval in a debug test binary and exclude document import, model generation and UI.

See [the setup instructions](../README.md) to build the test executable and set `QA`, `OUT` and `BIN`. From the repository root run

```sh
DIR="$QA/sustained"
(cd "$DIR" && shasum -a 256 -c SHA256SUMS)
for spec in "$DIR"/held*.json; do
  name="$(basename "$spec" .json)"
  "$OUT/py/bin/python" "$QA/run.py" "$OUT/$name" --generate "$spec" --binary "$BIN" --label run
done
python3 "$DIR/grade.py" "$OUT"/held{50,51,52}/text/run.json
```

The optional batched Rust test accepts several directories in `WB_PDF_FIXTURES` separated by the platform path separator. Each gets an isolated database. Process reuse affects the first query's timing. `scores.csv` contains first attempts, the starting revision and the final replay. The `extracted` and `found` columns count reference strings in imported pages and returned excerpts respectively. The `excerpts_returned` column counts PDF excerpts. `selected=1` is a replay with a selected turn. All files and measurements here are synthetic.

The last build ran seven consecutive unseen sets. Sets 46 through 48 scored 14, 18 and 19. A fourth set scored 14. Three additional independent authors then produced sets 50 through 52 for a full confirmation block with the very same binary. The grade command above evaluates those last three sets. All seven are included in the CSV.

## First use of each set

All scores used debug test builds. The first three revisions were uncommitted experiments. Each digest identifies the local test executable used at the time. Rebuilds can differ by toolchain and environment. The last revision also reran earlier sets. In the CSV those earlier rows are replays.

| Sets | Revision | Test binary SHA-256 |
| --- | --- | --- |
| 1–3 | `trial-1` | `765cbb0c278869f95e5a4634f8601891a6266a60e94aff8d25845fac0f1d37e8` |
| 4–6 | `trial-2` | `23ac68fc0e78c24de6450e0aa0f809638a7c7a96ffe376d2e912a32f27f155fc` |
| 7–9 | `trial-3` | `8117ad986aee5d4fad014426756684fdb47427935283dac3aa20cc164975dbc5` |
| 10–12 | `a0dfc36` | `baabbc323458b79426ab7a4fdbf6fe235085e7cbd3392be88b1fe3a025de6251` |
| 13–15 | `7433e4c` | `4effd789c718b494cf01dcd6bc25deb0d3e35ea3b7b391c71d9755546aa64e8a` |
| 16–18 | `b501bed` | `7271c25bf5506cc8ac19c3133bd4544d0d3342f72796d0b81424ad0f110c3fd9` |
| 19–21 | `453d125` | `a4291dd295c15a7750e1517eac6f37e4803b55816772ce3f64e2c75e6ac26bc1` |
| 22–24 | `d699ac4` | `75e0f70d432462b226c0e0b58734e1608252c25e0dec3c4bd45c4ce3bb158d69` |
| 25–27 | `1807c86` | `33677a94fb900fef214d0424cd3fd4d2c083d3dcab235c8aa7a3b6e9493d061d` |
| 28–30 | `8b2f923` | `513f2ff01272b11a3515444faaf73925a45f2666b1d3f8abd052147cbae9a949` |
| 31–33 | `32cfd66` | `db508f35cb2774c9e637bb2de095fb7aa7242b88491dfd379d0dd4bbd489d51a` |
| 34–36 | `64c35d3` | `8c64460480f57e560d24daf8678f34f9f4ef7a48876e6ce270815c00c69bc181` |
| 37–39 | `d59a007` | `042dbb78c30c8493e8a418f4a75e734a0902f4f65b00b83340ffbeac7179e843` |
| 40–42 | `1f30247` | `fd6af7ddb64c1ab2da3f2af359196fd981db0a5128f232ade9fc333e3861ddad` |
| 43–45 | `05fe4e3` | `13e569db441f64fa7cec61b6312ced41545bd9d680a9ed771d26c851b61a7dbc` |
| 46–52 | `03e9566` | `6728ff526caa3e192dc9d0c1ce119d97fda2b68dfb1cea96e8e12179566c5990` |
