# Fictitious 50-minute call

[Español](call-fixture.md)

The reference call has 34 turns (14 microphone and 20 remote), two languages, and ten questions. Both tracks are 16 kHz mono WAV files. Silence preserves the length and timing of the script. `schedule.json` records the text, language, track, start, and end of each synthesized turn.

## Generate the tracks

Run from the repository root on a Mac with Python 3, `ffmpeg`, and the macOS voices Daniel, Jorge, Samantha, and Mónica. Run `say -v '?'` to list installed voices. The generator writes two 96 MB WAV files and a manifest to a new test directory.

```sh
fixture="$(mktemp -d /tmp/whisperbuddy-call.XXXXXX)"
python3 scripts/whisperbuddy-call-fixture.py "$fixture"
for track in "$fixture"/*.wav; do
  ffprobe -v error -show_entries stream=codec_name,sample_rate,channels:format=duration -of compact "$track"
done
```

## Play through two separate sources

The player uses two explicit Core Audio outputs and synchronizes them to the same clock. A loopback test needs two virtual devices with independent inputs and outputs. List available outputs with `xcrun swift scripts/whisperbuddy-play-tracks.swift --list`.

In the commands, replace `Virtual Desktop Mic` and `Virtual Desktop Speakers` with your virtual device names. Set the first as the WhisperBuddy microphone and the second as the virtual remote input. Start capture, then run the player. Playback starts one second after the console notice, in addition to the time between starting capture and launching the player.

```sh
xcrun swift scripts/whisperbuddy-play-tracks.swift "$fixture" \
  'Virtual Desktop Mic' 'Virtual Desktop Speakers'
```

To try a ten-second segment around the agreement first, add `178 10` after the two devices. To test native system audio, repeat a segment with the same virtual device selected as the remote output in WhisperBuddy. macOS may request system audio or microphone permission depending on the source.

If Swift opens the devices but the virtual inputs receive silence, use FFmpeg's AudioToolbox output. The script resolves the device indices by name and starts one player per track. First try a 15-second segment with a turn on each track. The printed time is approximate, and the tracks may start a fraction of a second apart.

```sh
python3 scripts/whisperbuddy-play-tracks.py --list
python3 scripts/whisperbuddy-play-tracks.py "$fixture" \
  'Virtual Desktop Mic' 'Virtual Desktop Speakers' 9 15
python3 scripts/whisperbuddy-play-tracks.py "$fixture" \
  'Virtual Desktop Mic' 'Virtual Desktop Speakers'
```

## Checks and expected results

| Position in WAV | Action | Expected evidence |
| --- | --- | --- |
| 03:00 | Play the agreement to retain data for 30 days. | Confirmed microphone turn with a citation around minute 3. |
| 16:07–16:12 | The billing question is corrected to ask about the endpoint format. | The final suggestion answers CSV and can cite the complete question. |
| 22:45 | A change to 90 days is proposed. | The proposal stays pending and retains its own citation. |
| 24:40–26:20 | Stop and restart the test answer provider. | The audit and retry turns within that interval are saved. The provider answers again after restart. |
| 30:28–30:55 | Switch the remote source to Core Audio output with **Apply audio changes**, then switch back to the original virtual input. | The session stays active. Check for a gap on the remote track if it misses audio blocks, continuous microphone capture, and both signals returning. |
| 47:40 | Play the retention question without repeating the numbers. | The answer cites the approved 30 days and distinguishes the later proposal. |

The times in the table are positions in the audio. Record the offset against the capture clock. To measure an automatic answer, subtract the question end time in the manifest, aligned to the capture clock. For a typed question, start timing at submission. Check usefulness and citation accuracy before counting a suggestion toward the five-second target. A span of silent samples means there was no speech. To demonstrate track loss, interrupt the device or record the source-switch interval observed by the app.

To measure persistence, open a second terminal after creating the fictitious meeting and run the read-only observer. Use the exact meeting title and substitute the value the player prints at launch for `inicio_unix`.

```sh
python3 scripts/whisperbuddy-native-timing.py observe 'WB validación final Aster · 50 min' > /tmp/whisperbuddy-observations.jsonl
python3 scripts/whisperbuddy-native-timing.py align "$fixture/schedule.json" \
  /tmp/whisperbuddy-observations.jsonl --replay-start "$inicio_unix"
```

The result lists each turn, the position offset after alignment, and the interval from the end of speech to persistence. The observer polls every 250 ms. Word counts compare written forms and can mark a number or acronym rendered correctly in another form as a difference.

To replay queries against the text transcribed through Meet, create a new folder and add `--pilot-output /ruta/nueva/pilot.json` to the alignment command. This keeps the actual turn identifiers and aligns the clock to the start of the tracks. Use that folder as `WB_PILOT_OUTPUT` when you [run the Ollama check](validacion-ollama-0.1.41.en.md#reproduce-the-test).
