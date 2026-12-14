# Interview PDF evaluation for 0.1.52

[Spanish report](../../../../../docs/validacion-mac-0.1.52.md) · [English report](../../../../../docs/validacion-mac-0.1.52.en.md) · [Harness](../run.py)

From the repository root, recompute the aggregates with Python 3.

```sh
python3 src-tauri/tests/fixtures/pdf-interview/regression52/audit.py
```

The check validates the matrix, counts, denominators, distinct source manifests and agreement of the two entry points. It uses the manual route for totals. A second route, repeated rendering or a later run of a question never contributes a new question.

Each reserve has three independent fictional interviews. Each has a CV, role description, interview notes and project, two pages per file and two files per language. Each batch contains ten comparisons requiring both references across languages, ten unanswerable questions, ten direct Spanish lookups and four direct English controls. A reference requires the expected source, physical page and quoted words. Extra passages are allowed on positive cases. An unanswerable case passes only with no passage at all. The read column counts extracted reference phrases, before ranking. Comparisons have two phrases and unanswerable cases have none, so the 34 questions also happen to yield 34 expected phrases.

- `manifest.csv` records SHA-256 digests of the question manifest and the first Rust test executable for each reserve. The executable hash groups first runs using identical code. It is different from the installer hash.
- `summary.csv` contains counts per batch, layout, version stage and route. `p95_us` is the 33rd of 34 ordered retrieval times in microseconds. The tests ran concurrently with other jobs. These timings do not measure OCR, generation or end-to-end response latency.
- `first` is the first evaluation of that reserve on a candidate. Reserves 1–14 belong to development builds. Only 15 and 16 are new for the last build. `0.1.51` is the earlier build on the same questions. Any `replay` rows are repeats on the last build.
- `sustained` checks the original target of at least 16 of 20 comparisons and absences in each of the three batches. `strict` also requires at least 24 of 30 per main category across the reserve and 24 of 30 main questions in each batch. These checks are independent of the overall percentage.

The repository contains aggregate counts and hashes only for these reserves. They let a reader audit arithmetic and identify duplicate runs. They cannot reconstruct the unpublished prompts or prove the underlying labels correct. For public example data, see [the earlier regression fixtures](../regression51/README.md).
