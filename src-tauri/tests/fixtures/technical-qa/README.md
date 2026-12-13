# Technical questions with local evidence

[Español](README.es.md)

Each suite contains 30 synthetic questions across three separate TypeScript projects and their Markdown notes. These published cases are for regression testing. Use new, independently written questions to measure performance on unseen work.

## Prepare a local run

From the repository root, use Python 3.8+ with its standard library and Git 2.32+. The first command checks the frozen SHA-256 manifests, each suite’s rubric, case mix, source paths and evidence anchors. The second creates a new directory outside any Git project. It writes only the contents of `files`, with one local Git commit per `repo` and no remote. Neither command starts the app or contacts a provider.

```sh
QA=src-tauri/tests/fixtures/technical-qa
python3 "$QA/prepare.py" --check
OUT="$(mktemp -d)/sources"
python3 "$QA/prepare.py" --prepare "$OUT"
```

1. Use an isolated test profile. Run `blind`, then `reserve`, then any additional suites. In each, run `a`, `b`, `c` in order. Connect **only** the printed pair for the current domain, starting with `$OUT/blind/a/repo` and `$OUT/blind/a/notes`. Disconnect it before switching. Keep the fixture directory, real projects, personal notes and earlier answers out of the index. A cloud provider may receive the question and retrieved passages.
2. Follow the JSON `cases` order, Spanish on odd positions and English on even ones. Send only `question` in a clean conversation. Record the first complete answer, numbered citations with paths, line ranges and text, and elapsed time from request through retrieval to completion. Record the app version, model and settings separately. Count service errors as failures without retries.
3. Grade without seeing timing or provider. Compare meaning against `expected` and inspect actual cited lines against `files`. Require the requested language, correct result, conditions and units, and a workable fix or test when requested. Support current behavior with code and decisions with notes. Equivalent evidence is valid. `sources` contains anchors for reviewers. A source list alone earns no credit.
4. After grading, count a combined pass only for a fully correct, cited answer in **under 5,000 ms**. Report by language and kind. Each suite targets 24/30 overall and 15/18 engineering solutions, with six behavior and six comparison cases. See the [frozen rubric in Spanish](blind/rubrica.md).

Additional suites such as `fresh` use the same five files, `a.json`, `b.json`, `c.json`, a suite-specific `rubrica.md` and a `SHA256SUMS` manifest covering those four files. Freeze them before the first run.
