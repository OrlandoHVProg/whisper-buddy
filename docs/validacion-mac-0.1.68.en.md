# WhisperBuddy 0.1.68 for Mac

2026-12-15 · Apple Silicon · macOS 14.2 or later · [Español](validacion-mac-0.1.68.md)

**Local tests show gains in retrieval and answer handling.** A fresh online evaluation of this release is still needed. The target is at least 24 out of 30 correct, supported answers in each of two independent engineering sets. Each answer must be saved within five seconds of the UI action. The first visible text can arrive much earlier.

## Evidence included in the request

In a [matched comparison of 65 questions](comparacion-gemini-0.1.50-0.1.52-0.1.67.md), 0.1.52 included every required file for 60 questions and supplied 132 of 137 required files. The retrieval fix in `ee3e7af` included in this release reached 65/65 and 137/137. Extra files summed across questions fell from 84 to 4. The changes recovered missing helper functions and requirements.

On 0.1.68 the offline audit found all 2,466 expected passages in the requests for 810 regression cases across 81 synthetic source pairs. The top result supplied a required passage in 792 cases. Full coverage needed up to eight positions. These development cases measure the available context only.

## Reading the same responses again

The previous reader and `c776693` received the same saved responses and synthetic sources. Both accepted the same 169 historical responses and rejected the same eight. Text and status matched in 176 of 177 cases. One answer gained a local calculation. Passing the reader checks format and references. Reasoning errors can still pass.

The replay also covered the 15 available outputs from the [latest prompt trial](comparacion-instrucciones-gemini-0.1.67.md). These known cases helped diagnose the failures.

| Observed issue | Verified change |
| --- | --- |
| Two valid solutions failed because a comparison cited a rule or several examples shared a heading. | Both pass with their citations intact. References must match and inputs must differ. |
| An example claimed 21 when the proposed expression returned 18. | The reader blocks the contradiction. The case still lacks a correct answer. |
| Two responses omitted the current prices when the question named both caller and helper. | Both show the current values of 2 and 32 with citations to the two definitions. |

Two other responses gained a calculation trace. Eight outputs stayed identical. The local evaluator only supports a subset of integer operations in JavaScript and TypeScript. It never runs project or generated code. A valid citation alone cannot establish that the conclusion is correct.

## Gemini results

The [previous trial](comparacion-instrucciones-gemini-0.1.67.md) ran two prompt variants of 0.1.67 on 15 questions for 30 attempts. Fifteen failed with a 503, including one during streaming. Only four questions produced saved answers on both variants.

| Gemini 3.5 Flash-Lite variant | Correct with citations | Also saved in under 5 s |
| --- | ---: | ---: |
| Original prompt, retained | 6/15 | 1/15 |
| Shorter prompt, discarded | 4/15 | 2/15 |

Six of seven late correct answers had already missed the deadline when the first text arrived. These results cannot establish that the new build is faster. Local replay makes no calls, leaves the online scores unchanged and cannot measure service availability.

## Reproducing the tests

Prepare the [macOS dependencies](DEVELOPMENT.en.md) and run the commands below from the repository root. The [technical test suite](../src-tauri/tests/fixtures/technical-qa/README.md) contains synthetic sources and coverage checks. Reader tests are in [fields.rs](../src-tauri/src/whisperbuddy/providers/code_answer/fields.rs). Original provider outputs are excluded from the public fixtures.

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 WB_TECHNICAL_MODEL=gemini-3.5-flash-lite
npm test
(cd src-tauri && cargo test --locked --offline --lib)
(cd src-tauri && cargo test --locked --offline --lib technical_audit:: -- --ignored)
QA=src-tauri/tests/fixtures/technical-qa
python3 -B -m unittest discover -s "$QA" -p 'test_*.py'
python3 -B "$QA/audit_requests.py" --require-complete
```

## Release checks

- 589 Rust library tests passed, followed by two additional intent and argument checks. The default run excluded 34 optional tests. The UI suite passed 199 tests and skipped one. All 23 Python tests for the technical fixtures passed.
- Native checks covered text PDFs, scans, margins and blank pages, synthetic screenshot OCR, localized errors and unsaved calendar events. The search model and Calendar entitlement passed verification.
- The DMG check rejected a copy with overly restrictive permissions on a license notice. After fixing the permission and rebuilding, the read-only mounted image passed checks for version, ad hoc signature, modes, resources and absence of private components.
- The app identifier and updater public key match 0.1.52. The updater test rejected a modified archive and a changed version before installing the valid package into a temporary application. The community build is unnotarized.

[Development guide](DEVELOPMENT.en.md) · [Install on Apple Silicon](whisperbuddy.en.md#install-on-apple-silicon)
