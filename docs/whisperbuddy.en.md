# Install and use WhisperBuddy

[Español](whisperbuddy.md)

## Install on Apple Silicon

WhisperBuddy requires an Apple Silicon Mac running macOS 14.2 or later. Download the DMG from [GitHub Releases](https://github.com/OrlandoHVProg/whisper-buddy/releases/latest). Download `SHA256SUMS.txt` from the same release and save it alongside the DMG. In Terminal, change to that folder and run:

```sh
shasum -a 256 -c SHA256SUMS.txt
```

Check that the DMG reports `OK`. Open the DMG and drag **WhisperBuddy** into **Applications**.

The public DMG is ad hoc signed and unnotarized. If macOS blocks it, verify the SHA-256 checksum first. After trying to open the app, go to **System Settings → Privacy & Security → Open Anyway**, if macOS offers that option. If your Mac restricts it, [build your own copy](#build-and-verify) or use a distribution approved by your organization. [Apple's instructions for opening an app](https://support.apple.com/en-us/102445).

## Update WhisperBuddy

If you use 0.1.48 or earlier, finish any active capture, back up your data, quit the app and install the new DMG once. These versions cannot check for updates.

Starting in 0.1.49, WhisperBuddy checks GitHub for the latest stable public release at launch. When a new release is available, choose **Review update** in the library. **Not now** hides the notice until your next launch. In **Settings → Updates**, you can see your version, turn off **Check when WhisperBuddy opens**, or check manually. Find [WhisperDev](https://whisperdev.es/) in the library and at the bottom of Settings.

- In an installed community build, choose **Install and restart** from the library. The app checks the version again, downloads the package and verifies its signature before replacing itself. History and models live outside the app bundle. macOS may ask for permissions again.
- If the download is interrupted, the signature fails or the release changes, check again. If you only see **View on GitHub**, keep your original installation method. Custom signatures, private builds and releases without an update package require manual installation.
- The startup check uses HTTPS without an account or token. GitHub receives the IP address and standard network headers. The request excludes audio, meetings, local sources, credentials and the installed version. You can continue working offline and try again later.

## Set up your first meeting

1. Open **Settings → Window & language → Interface language** and select **English**, **Español**, or **System**. The app applies the change immediately and remembers it after relaunch. The interface and the transcript have separate language settings.
2. Select **New meeting**, choose a meeting or interview profile and enter the title and any preparation notes. Click **Continue** to open **Session settings**. Set **Transcription language** to **Spanish and English**, **Spanish only**, or **English only**.
3. Under **Local transcription**, **Recommended** marks **Parakeet Ultra** for bilingual meetings and **Whisper Turbo** for either language on its own. Ultra detects English and Spanish automatically. Turbo uses Metal on Apple Silicon and supports a fixed language. The model follows the language until you select a model manually. Ultra always detects the language automatically. If your saved choice has been retired, the selector uses the recommended model. Click **Download model** the first time you use it, including if you change the default under **Settings → Transcription**. After downloading, transcription works offline.
4. Choose an [answer provider](#answer-providers-and-permissions). You can leave **Auto-Answer** off and request suggestions manually. To save audio for later review, turn on **Save WAV tracks** before starting. Click **Create meeting**, then **Start capture**. Grant the microphone and system audio permissions when macOS prompts you. Core Audio can take a moment to open the tracks.

### Select a calendar event

Click **Choose from Calendar** in the library or during setup. If prompted, grant full access in the macOS Calendar dialog. If WhisperBuddy shows **Allow Calendar access**, click it to open the prompt. If you already declined, choose **Open Calendar Settings**, grant access to WhisperBuddy, and return to the picker. **Check again** refreshes the list. Select an event from the next seven days to use its title and time. Choose **Set up without an event** from the library or **Back to setup** if you already started. WhisperBuddy reads events through EventKit.

For a recurring meeting, choose its occurrence for that day. When Calendar provides series and occurrence identifiers, WhisperBuddy groups the dates. From the library's calendar picker, choose **Open this session** if the occurrence already has one or **Set up another session** to add a new occurrence to its group. To reuse sources or refer to what was discussed previously, see [Reuse or delete a session](#reuse-or-delete-a-session).

### Capture your voice and the other participants

Under **Settings → Audio**, set **Microphone** to the input you use in the call. Set **Remote source** to **System output**, and set **Remote device** to the output the call is actually playing through. Leave **Audio app** on **All audio from selected output** to capture that entire output. **Use default devices** restores the macOS defaults.

To isolate an application, start playing audio in it, click **Refresh audio sources**, and choose the process under **Audio app**. A browser helper process may cover several tabs. If you already route the call through a virtual audio input, choose **Virtual input** and select that input separately from the microphone.

Before joining, choose **Settings → Audio → Test audio for 10 s**. Speak and play sound on the remote source. Each track reports sound, a low level or a lack of incoming data. You can stop the test at any time. It runs on your Mac without saving audio, creating a meeting or contacting a provider.

For Bluetooth headphones, choose the MacBook microphone as input in both the call and WhisperBuddy and the headphones as output. This lets macOS use the headphones' higher-quality listening mode. If an output disconnects, reconnect it and use **Settings → Audio → Reconnect audio**. To select a different source during a call, change it in **Audio sources**, then click **Apply audio changes**. The other track can continue capturing and the transcript marks any gap. [Apple's guidance on Bluetooth audio quality](https://support.apple.com/en-us/102217).

The microphone can pick up the other participants when you use speakers. WhisperBuddy filters overlapping microphone turns when they repeat at least 70% of the remote words in order. It retains replies of three words or fewer and replies made after the remote turn ends. If a local transcriber stops, WhisperBuddy retries that track after 2, 10, and 30 seconds and marks the gap. If the track still fails, use **Retry** on its status indicator or pause and resume the capture.

## Use WhisperBuddy during a call

Click **Float** for a translucent toolbar with **Transcript** and **Assistant** open. The captions icon and lightbulb toggle those panels. Drag an empty part of the top bar to move it. Use the left corners to resize and the pin to **Keep on top**. Floating controls can be clicked while your call retains keyboard focus. Use **Type** to expand the app before entering a question. **Settings → Window & language → Floating background opacity** adjusts the background without dimming the text. [Controls and shortcuts](interface.en.md).

| Shortcut | What it does |
| --- | --- |
| `⌘↩` | Uses **Reply** to suggest what to say in response to the latest confirmed remote turn, even with Meet in front or Auto-Answer muted. |
| `⌘⇧↩` | Opens the native screen picker during capture, even when another app has focus. Confirm the preview before attaching it. |
| `↩` | Sends the question you typed in **Assistant**. |
| `⌘⇧J` | Toggles Assistant and split view when WhisperBuddy has focus. |

Pausing or ending capture releases the global shortcuts. If a shortcut conflicts with another app, use its on-screen button. The native screen picker can bring WhisperBuddy forward. To finish recording, click **End**, then **Confirm end** within five seconds.

The live transcript distinguishes draft captions from confirmed turns. WhisperBuddy finalizes pending speech when you pause or end capture. Both tracks can reuse technical spellings from recent turns in the meeting. For example, an earlier mention of `OpenTelemetry` can restore that spelling when a later turn is finalized. Use the pencil icon or **Review** on a saved turn. To change the text or speaker without approving the classification, click **Save correction**. To approve the classification, click **Confirm classification**. If the text changed, **Original text** shows what the speech engine recognized. The speech bubble with an arrow asks for a reply to that particular turn.

**Reply** suggests a contribution you can make in the conversation. Ask for a technical alternative to get a proposal, the reasoning behind it, and a way to check it. You can also ask **Assistant** to formulate a question for the group. Facts about the meeting or project link to their sources. Open a citation before relying on a number, name, or negation.

**Auto-Answer** checks whether a confirmed remote turn contains a complete question or request addressed to the participants. It can extract the question while preserving the original turn as context. Use **Mute** in **Assistant options** or **Auto** on the toolbar to cancel an automatic request in progress. A valid question stays in the Assistant history with **No answer** if evidence was insufficient. A manual **Retry** can use up to two confirmed turns from the next 30 seconds as well as prior context. Manual questions and **Reply** remain available. **Details** shows the model, response time, and which types of excerpts were used. Saved responses and their available citations reopen with the meeting.

Auto-Answer can count silence already observed after a complete direct question in both Gemini Flash and Gemini Live. It waits at least 220 ms for a correction and keeps the full delay without a fresh reading. Parakeet can start decoding locally during the pause. It discards that result if speech resumes.

For short factual questions, the default Flash model can select supporting passages. WhisperBuddy shows the original wording, citation and review status. The selected question cannot serve as its own evidence. Live can limit authorized audio to the question with a short lead-in while keeping earlier evidence as text. Advice and detailed explanations keep their normal format.

### Control screen visibility

**Settings → Window & language → Hide when sharing the screen** is on by default and remembers your last choice. You can change it during capture, including in the floating window. It asks macOS to exclude WhisperBuddy from screenshots and screen sharing. For Meet, share the intended tab or window. If presenting the entire monitor, check from a second participant's view because the capture method determines whether exclusion is honored. Turn off **Hide when sharing the screen** when you want to show WhisperBuddy. [Screen-sharing behavior and tests](screen-sharing.en.md).

### Attach a PDF or screenshot

- In **Assistant → Sources and attachments**, use **Meeting PDF** for a single session or **Profile PDF** to add it to this session and offer it in new ones with that profile. A new meeting does not include it on its own: select **Include in session** to use it. Choose which PDFs may send excerpts to Gemini for this session. Existing PDFs from earlier versions and new copies start with local access only. Text PDFs are extracted page by page. Image-only pages use English and Spanish OCR on the Mac. Citations show physical page numbers starting at one. Use an unencrypted PDF with at most 500 pages and 50 MiB.
- In Interview, attach your résumé, posting and practice guide separately. Your notes can hold both what you want to say and what is only for you, such as your minimum or a doubt. The assistant tries not to tell it in answers for the interviewer, and gives it to you if you ask. It is a help, not a guarantee. Check each answer before you say it, and do not authorize a PDF that Gemini should not read. If an older scan lost text, import the original PDF again. [Interview PDF retrieval](pdf-retrieval.en.md).
- During capture, click **Capture** or press `⌘⇧↩`. From a saved meeting, use **Take screenshot** under **Sources and attachments**. Choose a window or screen in the native picker, check **Screenshot preview**, and click **Attach to this meeting**. Keep **Add without replacing** for additional images or choose which screenshot to replace.
- Click **View attached screenshot** to see its time and recognized text. Enable **Allow sending the text to the remote provider** on the attachment to allow OCR excerpts in cloud requests. The image stays on the Mac. **Remove screenshot** invalidates its citations, and a replacement needs its own permission. [Integration details and tests](integrations.en.md).

## Save your Gemini API key

1. Create a key in a project you control in [Google AI Studio](https://aistudio.google.com/apikey). The project controls which models you can access, along with quota and billing. [Gemini API key guide](https://ai.google.dev/gemini-api/docs/api-key).
2. In **Settings → Assistant**, select **Gemini Flash · text** under **Configure provider**. Paste your key into **Gemini API key** and click **Save** for macOS Keychain, or select **Enable encrypted local storage**. Dots in the field indicate a saved key.
3. In a test meeting, use **Reply** after a confirmed remote turn or type a question in **Assistant**. If your project lacks access to the default model, open **Edit model** and set **Response model** to a compatible model enabled in your project. For **Gemini Live · audio**, enable that provider's audio permission separately.

You can switch from Keychain to a locally encrypted credential. Select **Enable encrypted local storage**, enter a **Local password** with at least 12 characters, and repeat it in **Confirm password**. To reuse a previously saved key, select **Copy key from Keychain**. Click **Enable**. macOS may request Keychain access during migration. The app uses Argon2id and XChaCha20-Poly1305 for the credential file in its data folder.

When you relaunch WhisperBuddy, use **Unlock key** once in **Settings → Assistant** to use the locally encrypted key for all requests in that run. **Lock key** clears access until you unlock it again. Keep the password separately from your data backup. You need it to unlock the restored file on another Mac.

## Answer providers and permissions

Choose **Settings → Assistant → Default provider** to keep Gemini or Ollama selected. You can also save the provider and model during setup. These preferences do not grant audio or file access. Each session remembers the current model when switching providers. If Gemini is unavailable, the app keeps your choice and reports the problem.

Use **Settings → Assistant → Configure provider** and **Edit model** to configure your preferred provider and **Response model**. During a call, switch the current provider in **Assistant**. **Answer length** applies to typed questions, **Reply**, and Auto-Answer. Choose **Brief**, **Standard**, or **Detailed**. A standard technical proposal starts with what you can say on the call and covers how it works, when the alternative fits, and how to verify it. Choose **Detailed** for more explanation of the proposal, risks, and checks.

| Provider | Setup | Data used |
| --- | --- | --- |
| **Local Ollama** | Install Ollama, start it with `ollama serve` if it is not already running, and run `ollama pull gemma3:4b`. WhisperBuddy uses `127.0.0.1:11434` without a proxy. It warms the model when capture begins and uses a 30-minute keepalive. You can change the model in Settings. | The question and retrieved evidence stay on the Mac. |
| **Gemini Flash · text** | Save your Gemini key. The default is `gemini-3.5-flash-lite`. You can select `gemini-3.8-flash` in **Response model** if your project supports it. | The question, preparation brief, and relevant excerpts available to the provider. Sources with **Whole files** can also send entire files. In Interview, authorized PDFs that are not very long go whole: once when the session opens, to separate what your notes keep back, and with each question. |
| **Gemini Live · audio** | Use the same key and choose `gemini-3.8-live` or a compatible model. In **Session settings**, select **Allow audio for Gemini Live**. During capture, the switch is **Assistant options → Send up to 12 seconds of recent audio**. | Text context. During capture, automatic replies and free-form questions can include up to 12 seconds of recent audio. Each request opens a new connection using the local session record. |
| **Simulator** | Select it in session setup or the Assistant panel to exercise retrieval and citations without credentials. | Data stays on the Mac. |

With Gemini Flash, ask what a function returns to get the relevant condition and calculation. If you ask for a fix, the assistant can propose a change that does not exist in the repository. Look for an example test with an expected outcome and check the citations for current behavior. For Spanish questions such as “Dos procesos intentan reservar el último asiento. ¿Cómo lo resolverías?”, Auto keeps the problem statement from the same turn to guide retrieval.

For these technical questions, `gemini-3.5-flash-lite` uses a medium [thinking level](https://aistudio.google.com/docs/thinking) and a limit of 4,096 tokens for standard manual answers. The complete answer takes a few seconds longer than in Brief. For a standalone standard answer using Git and optional authorized notes, without a brief or selected turn, the app checks references for each kind of source and shows the full answer once it has been checked. Ask for the output for a specific input, then open the code and note citations to check implementation and agreement separately. Detailed answers use high and 4,608 tokens. Brief and automatic answers use low. Limits include reasoning and the answer. On `gemini-3.8-flash`, manual questions with code keep the low level and limits of 2,048 and 2,560 tokens for standard and detailed answers. Factual citation selection and Gemini Live keep their existing settings.

**Gemini Live** requires permission for each meeting. Only audio captured after you grant permission is eligible. Pausing, ending capture, changing audio sources, provider or response model, or withdrawing permission clears the buffer and cancels pending audio transfers. Written questions asked while paused or after the meeting use text only. Saved WAV files stay on the Mac.

After a completed Gemini Live request, the local `providers.jsonl` entry includes `liveAudioSent.frames` and `liveAudioSent.pcmBytes`. These count audio frames written to the WebSocket by the client and the raw PCM bytes before encoding. A text-only request reports zero for both. The service accounts for audio tokens separately.

Live drops only digital silence at the beginning and end of the audio window. It keeps internal pauses and quiet samples. A fully silent window sends text only. With the default Live model, WhisperBuddy displays the complete transcript when generation ends. The service’s final token counts may arrive too late. Local timings are recorded in `liveTiming`.

Select a turn and choose **Compare** to check it against authorized notes and code. **Uncited sources** identifies groups passed to the assistant that lack a citation in its answer. When all citation texts are available, **Check the duration** flags amounts and units absent from the cited passages. It handles hours, days, weeks and months in English and Spanish. A matching duration alone cannot establish approval. Open each citation to check that it supports the claim. If a result is too broad, include a heading, filename, or function name in your question. A test or a requirement can describe intended behavior even when the current implementation differs.

The local transcript keeps recording and saving to SQLite during provider or network outages. Click **Retry** after the provider comes back or switch providers before retrying. [Gemini 3.5 Flash-Lite](https://aistudio.google.com/docs/models/gemini-3.5-flash-lite) · [Gemini 3.8 Flash](https://aistudio.google.com/docs/models/gemini-3.8-flash) · [Gemini 3.8 Live](https://aistudio.google.com/docs/models/gemini-3.8-live).

The assistant searches the whole meeting by words and by meaning, then adds recent turns and reviewed statuses. You can ask in Spanish about a meeting held in English, or the other way round. The comparison runs on the Mac. For a reply anchored to a confirmed turn, the assistant prioritizes its topic and up to four previous turns from the last 40 seconds. An explicit topic narrows the linked notes and code to relevant passages. For a follow-up like “How would we do that?”, the nearby turns guide the search. Local source excerpts, PDF excerpts, screenshot OCR, Live audio, and full transcripts for cloud summaries each have their own permissions.

## Use Markdown notes and Git repositories

1. In meeting setup, open **Local sources**. Use **Add Markdown note**, **Add Markdown folder**, or **Add Git repository**. Pick a `.md` file, a folder of Markdown notes, or the Git repository root. If a Markdown note contains a `ruta` property pointing to a repository on your Mac, **Authorize repository** adds it separately. The sources are indexed in the background.
2. Select **This meeting only** for single-session access or **Save to this profile** to reuse the source. The session where you add it includes it. Other existing sessions do not change: to use it in one of them, add it there too. New meetings list it unselected: choose **Include in this session** where you need it. For remote providers, **Allow sending to the cloud** authorizes excerpts from the selected source. A short file may go in full. Turning it on shows **Whole files**, a separate permission: Gemini Flash can receive entire files of that source with each question, even if you do not mention them. If everything authorized fits in about 150,000 characters, all of it goes. Otherwise the files that were found go, with the ones related to them. In Interview, notes are not sent this way, even if a linked repository holds them too. Both permissions start off for newly linked sources. If you already allowed a source in the cloud before 0.1.80, the app asks you when it opens which ones may send whole files. The ones you leave out stay as they were. **Decide later** changes nothing, and the question returns the next time the app starts. Changing a source's scope clears them.
3. In **Assistant → Sources and attachments**, look at the count for PDFs, attached screenshots, and local sources. The **Local sources** panel shows which sources are linked, which the selected provider can use, and their indexing status. You can add, reindex, or remove a source during a meeting or from its history. Remove a source before moving its original file or folder.
4. Ask a question or use **Reply** with the sources linked. A Markdown citation opens the original-language passage with its heading or block. A Git citation shows the path, lines, and commit or **Local changes**. **Open original file** opens the note in your editor. For notes in a recognized Obsidian vault, it tries to jump to the cited passage there. You can ask in English about Spanish notes or in Spanish about English notes and code. The assistant uses the language of your question.

If an authorized repository contains `graphify-out/graph.json`, WhisperBuddy reads it in the background to locate functions, files, callers, and related code. Citations are checked against the current code. If the graph is missing or stale, including when tracked files have changed, WhisperBuddy falls back to FTS5 text search. The `local-context.sqlite3` index stores excerpts and their session or profile permissions. Protect its backups alongside your meeting history. [Index design and limits](local-context-design.en.md).

## Review and export meeting deliverables

In an empty library, try the offline example. Once you have saved sessions, search **Confirmed decisions** or **All excerpts** and filter by series. Select a match to open its source. Use the bookmark by a timestamp to flag a turn for review. **Save for review** keeps a suggestion separate from the meeting evidence.

Open **Review and deliver → Topics**. Editing the speaker or wording does not approve the classification. Give related turns the same topic. Select the decisions or requirements to include in tickets and confirm their classification explicitly. Review imported classifications and suggestions before delivery. A turn with multiple statements can have one confirmed classification. **Prepare delivery** works without a generated summary. Copy a single ticket with evidence or save the four files. Changes flag affected drafts for review. Files already saved elsewhere keep their previous content. Interviews have a separate view for questions and nearby answers.

Correct the numbers, names and speaker labels in the transcript first. Classify decisions, requirements and pending proposals. In action items, add an owner and due date when the meeting explicitly established them. A decision that supersedes a prior one can retain a link to it.

Open **Review and deliver → Prepare delivery** after the call, or **Deliverables** during capture. Choose **Transcript**, **Minutes**, **Tickets**, or **Brief**. Use **Show Markdown** to view the raw text and **Copy Markdown** to copy the selected document. **Save all four** creates a new folder with `transcripcion.md`, `acta.md`, `tickets.md`, and `brief-claude.md`. Keep the files together so their relative links to the transcript work. The ticket template is in English. Add an English **Summary for the minutes** during turn review if you need that wording in the draft. During capture, **Refresh snapshot** includes newly confirmed turns.

## Generate and save a meeting summary

1. Open a finished meeting and click **Review and deliver → Summary**. Under **Process with**, **Local · no model** extracts key points on the Mac. **Local Ollama** and **Gemini Flash · text** synthesize the confirmed transcript in sections, from the first turn to the last. Each time you use Gemini, select **Send the full transcript to Gemini for this summary**. The summary uses the selected session's transcript.
2. Click **Generate draft**. Review agreements, actions and proposals separately and click the cited time to open a source turn. A model-generated draft relates topics and later corrections across the meeting. Suggested agreements, actions and proposals are marked for review. The underlying transcript and its review status remain available. Owners and dates come from the cited evidence. If the model fails on part of the transcript, the draft shows where it used extracted passages as a fallback. **Cancel summary** stops generation.
3. Use **Edit** to correct names, figures, or wording. The draft persists when you close the review or export. **Regenerate** makes a draft from the current transcript and **Restore previous draft** returns to the preceding version.
4. Choose **Export → Save PDF**, **Save Markdown**, or **Save note to folder**. The folder option writes a dated Markdown note with the session ID into a folder of your choice. You can choose your regular notes folder or a vault. Exporting a different version to that folder creates a separate revision.

## Reuse or delete a session

When setting up another session, select open items in this series. The linked text stays on this Mac and follows corrections to the original. The selection alone never adds excerpts to an assistant request. Use **Follow-ups** to resolve or reopen an item without changing the original minutes. Deleting its source session removes the link.

Click **Set up another session** on a session row to reuse its title, description, profile, transcription language and the profile files that session used. Review the copied PDFs and local sources. The new session has its own transcript and appears within the same meeting group. Click a group header to expand or collapse its sessions.

To continue a topic from a prior session, enable **Use the previous conversation as context**. Citations to those turns show the prior session's name, time, and speaker where known. To let a remote provider use those excerpts, enable **Allow cloud access** in the previous-session section. In an interview with Gemini Flash, the app asks during setup whether Gemini may read your notes before starting. With **Yes, in full**, Gemini gets that conversation and the authorized note folders of up to 40 files in full, sets aside what is only for you before the first question and takes them into account in every answer. With **No, only excerpts** it gets what relates to each question. You can change it later in **Read notes before starting**, in the assistant options. **Model that reads the notes** sets who does that reading, apart from the response model. [What stays private](interface.en.md). Copied local sources start with their cloud permissions off. **Apply permissions from the previous session** restores the previously approved permissions for those sources so you can review them before creating the session.

**Delete session** asks for confirmation and removes its transcript, attachments, saved answers, and retained audio. Follow-up sessions keep their own data and copied PDFs. The previous conversation stops appearing in their context. Manage original notes, repositories, exports, and any published copy in their respective locations.

## Data and backups

The data directory is `~/Library/Application Support/com.orlandohurtado.whisperbuddy/`. `meetings.sqlite3` stores the meeting history, saved answers, and citation references. `local-context.sqlite3` stores the Markdown and Git index. The folder also contains downloaded models, saved attachments, and provider metrics. PDF text is stored by page. If **Save WAV tracks** is enabled, look for a file per track in `recordings/<meeting-id>/` for each span between pauses.

Once you pause or end capture, open a turn and click **Listen to excerpt** to hear up to 20 seconds of that turn with a second of context on each side when available. New recordings include a local timing index (`.timing.json`) to track device switches and interruptions. Playback positions for older recordings are approximate.

To remove the recordings and their timing indexes while keeping the transcript, use **Settings → Audio → Delete audio only** and confirm. If you delete while paused and want to stop saving audio when you resume, also clear **Keep audio on this Mac (WAV)**.

To back up, quit WhisperBuddy and copy the entire data directory to a protected location. To restore it, quit the app, move the current directory aside, and copy the backup into place. Reopen, check that your meetings appear, and open a citation. Keep the previous folder until you've verified the restore. On a different Mac, configure Keychain credentials again or unlock the locally encrypted Gemini credential with its password.

## Run an optional private archive

The archive receives only the four Markdown deliverables you choose to publish. The Mac runs capture, transcription and provider requests. The server uses SQLite on a persistent Docker volume. Use Docker Engine or Docker Desktop with Docker Compose 2.20.2 or later.

From a checkout, run these commands to create two independent tokens and start the archive. Keep your existing `deploy/.env` when you update the server.

```sh
cd deploy
test ! -e .env && (
  umask 077
  printf 'WHISPERBUDDY_PORT=8790\nWHISPERBUDDY_PUBLISH_TOKEN=%s\nWHISPERBUDDY_VIEW_TOKEN=%s\n' \
    "$(openssl rand -hex 32)" "$(openssl rand -hex 32)" > .env
)
docker compose up -d --build --wait
curl --fail --silent http://127.0.0.1:8790/health
```

The health check should return `{"status": "ok"}`. Open `http://127.0.0.1:8790/` and sign in as `viewer` with `WHISPERBUDDY_VIEW_TOKEN`. That token can read every published meeting. Keep the publishing token private and protect a separate copy of the `.env` file. Compose binds to loopback. For a remote server, create a tunnel with `ssh -N -L 8790:127.0.0.1:8790 user@server` or use an HTTPS proxy with `Authorization` forwarding and a 12 MiB request body limit.

In **Settings → Publishing**, save `WHISPERBUDDY_PUBLISH_TOKEN` as the **Publishing token**. In a finished meeting, open **Review and deliver → Prepare delivery → Publish to private server**. Enter the **Server URL**, review the four files and click **Publish meeting**. Republish the same session to replace its four documents. To remove an archive copy, the server accepts `DELETE /api/meetings/<id>` with the publishing token as a Bearer credential.

From `deploy/`, back up the running archive:

```sh
umask 077
snapshot_dir="$HOME/WhisperBuddy Backups"
mkdir -p "$snapshot_dir"
snapshot="$snapshot_dir/whisperbuddy-$(date +%F-%H%M%S).sqlite3"
docker compose exec -T whisperbuddy python storage.py backup > "$snapshot.tmp" && mv "$snapshot.tmp" "$snapshot"
```

Once the backup succeeds, restore it into a separate Compose project and empty volume:

```sh
docker compose -p whisperbuddy-restored build
docker compose -p whisperbuddy-restored run --no-deps --rm -T whisperbuddy \
  python storage.py restore < "$snapshot"
WHISPERBUDDY_PORT=8791 docker compose -p whisperbuddy-restored up -d --wait
```

In `http://127.0.0.1:8791/`, verify you can open a meeting, follow a citation, and download the original files. Use a fresh project name for each restore test. Stop the test instance with `docker compose -p whisperbuddy-restored down` when finished. From the repo root, `python3 deploy/test_deployment.py` exercises authentication, persistence, updates, backup, and restoration with fictitious data. [Server API and operating details](self-hosted.en.md).

## Build and verify

Use Xcode and its command-line tools, stable Rust, Node.js 24, and CMake. Install the command-line tools with `xcode-select --install` if needed. Ninja can speed up the build. npm and Cargo dependencies are pinned by their lockfiles. If you use Homebrew, install CMake and Ninja with `brew install cmake ninja`.

```sh
git clone https://github.com/OrlandoHVProg/whisper-buddy.git
cd whisper-buddy
npm ci
./build-mac.sh --bundles app,dmg
open src-tauri/target/release/bundle/macos/WhisperBuddy.app
```

The ad hoc signed app and DMG are under `src-tauri/target/release/bundle/`. Use `hdiutil verify` on the DMG and `codesign --verify --deep --strict` on the app. For development, run `source scripts/macos-env.sh` and `npm run tauri -- dev`. Quit the installed app first if it shares the development build's bundle identifier. Use a dedicated test account or fake data when testing storage migration.

```sh
npm test
npm run build
source scripts/macos-env.sh
export MACOSX_DEPLOYMENT_TARGET=14.2 CARGO_INCREMENTAL=0
node scripts/fetch-onnxruntime.mjs
(cd src-tauri && cargo test --locked --tests)
```

Ignored Rust tests require the audio assets, engine or service named by each test. On Apple Silicon, `bash scripts/test-whisperbuddy-integrations.sh` tests PDF extraction, OCR, screen image handling and calendar event conversion. Use fictitious data when testing capture or cloud calls. The build verifies the ONNX Runtime hashes before bundling it and includes the notices for ONNX Runtime and the MIT-licensed NexQ code. Parakeet Ultra and Whisper Turbo download separately under their respective model licenses. [Provenance and model licenses](provenance.en.md) · [ONNX Runtime](https://pypi.org/project/onnxruntime/1.24.2/) · [Whisper.cpp](https://github.com/ggml-org/whisper.cpp/blob/master/LICENSE) · [Validation](validation.en.md) · [Reference call](call-fixture.en.md).

### Preserve macOS permissions across updates

The community build uses an ad hoc signature. After an update, macOS may ask again for access to the microphone, system audio, Calendar or Keychain. Verify the app before granting the permissions you use. If **Settings → Assistant** shows **Allow access**, select it to authorize access to the existing entry. Test with a fictional question. [Build and verify your own copy](DEVELOPMENT.en.md#package-for-apple-silicon).
