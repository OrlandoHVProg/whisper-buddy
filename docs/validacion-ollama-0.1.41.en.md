# WhisperBuddy 0.1.41 · Factual answers in Ollama

[Español](validacion-ollama-0.1.41.md)

We ran the ten questions from the fictitious 50-minute call again, using the same audio transcribed by Parakeet Ultra and the same local Gemma 3 4B model. The harness uses the production retrieval, Ollama request, and citation reconstruction paths. Latency includes retrieval through the complete validated response. These measurements are separate from the Meet run.

## Results

The last run on 0.1.40 scored 0 out of 10. Version 0.1.41 scored **10 out of 10 in each of five runs**, with correct content and citations in **624–797 ms** once the model was loaded. The team also repeated a query against an authorized Obsidian note and Git file. Both facts and citations appeared in **757–827 ms**.

| Question | Retrieved fact | Original citation | Range across five runs |
|---|---|---|---:|
| Invoice ID | ABC74 | 04:17 | 659–682 ms |
| Owner of the export checklist | Camilla | 06:48 | 693–714 ms |
| Approved staging budget | 58 euros, superseding the earlier amount | 10:02 | 637–648 ms |
| Approval for Slack integration | Requires Security approval | 12:59 | 631–645 ms |
| Export format | CSV | 01:34 | 758–784 ms |
| Sending the invoice by email | The meeting says not to forward it | 04:17 | 633–646 ms |
| Issues in the report | 27 | 24:55 | 677–726 ms |
| Retry limit | Six attempts | 25:20 | 624–644 ms |
| Export checklist date | December 4, 2026 | 06:48 | 634–643 ms |
| Agreed retention and later proposal | 30 days confirmed and 90 days proposed | 03:00, 03:13, and 22:45 | 764–797 ms |

Ollama returns the identifiers of authorized turns or documents in a structured format. The app validates each identifier and displays the original passages with their citations. An invalid or empty selection indicates insufficient evidence. A question cannot serve as evidence for its own answer. A follow-up about a decision and a later proposal retrieves the proposal passage when one match stands out. Two equally relevant proposals remain ambiguous. The technical proposal path remains available for questions such as “Who should own this?” The answer's context count reflects the passages sent to the model.

Loading history reevaluates automatic decision labels based on statements of uncertainty. User edits are preserved. When an answer draws a fact from a reviewed summary, it attributes the fact to the summary and keeps the citation to the turn.

## Reproduce the test

Generate the tracks and the manifest. Set `WB_PILOT_FIXTURES` to the directory containing `schedule.json` and both WAV files. To generate fresh Parakeet output, choose an output path that does not exist and run the commands from the repository root. [Fictitious call](call-fixture.en.md).

```sh
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
export WB_PILOT_FIXTURES="$fixture"
export WB_PILOT_OUTPUT=/ruta/a/la/salida/asr
export WB_PILOT_MODEL=/ruta/al/modelo/parakeet
(cd src-tauri && cargo test --locked --lib synthetic_dual_track_real_parakeet_fifty_minutes -- --ignored --test-threads=1 --nocapture)
```

Once `WB_PILOT_OUTPUT` contains `pilot.json`, run the check with Ollama listening on localhost and Gemma 3 4B available.

```sh
export WB_PILOT_OLLAMA_MODEL=gemma3:4b
(cd src-tauri && cargo test --locked --lib real_ollama_answers_from_fifty_minute_pilot -- --ignored --test-threads=1 --nocapture)
```

The harness requires all ten answers with citations and saves one JSON record per run to `WB_PILOT_OUTPUT` with each case's latency, answer text, and sources.
