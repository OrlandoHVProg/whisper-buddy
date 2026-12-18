# Independent question bank

Forty questions, half in Spanish, written by a separate session that was told what the product does, not how it works or what had failed. Each case has its own source files, the files an answer must cite, an answer key and assertions that were run with Node.

Use it to measure a change to source selection or instructions before any request to a provider. Do not adapt the code to a single case: a failure is a reason to look for the general cause, and the rest of the bank shows whether the fix generalizes. The final series of a release never uses these questions.

    cargo test --lib offline_question_bank -- --ignored --nocapture

`WB_QUESTION_BANK` points the same check at another folder with a `cases.json`.
