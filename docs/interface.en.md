# The WhisperBuddy interface

[Español](interface.md)

Open **Settings → Window & language → Interface language** to follow the macOS language or choose English or Spanish. The app remembers your choice and applies it even during capture. Each meeting keeps its own transcription language.

Settings groups audio, transcription, the assistant, window and language, and publishing in a sidebar. Use the arrow keys to switch sections, Home or End to jump, Tab to enter the controls and Escape to return. From the library, the sidebar shows the default provider for new meetings.

Open **Updates** from Settings and the same section remains selected when you return. If you opened the library notice, closing the dialog returns focus to the notice or to the library heading if the offer is no longer available.

**Check the PDFs before you start**

You can add files in either setup step. In the second step, expand **Attach PDF documents** or **Review PDFs**. Adding a file brings its row into view. If two files have the same name, check their position in the list and whether each came from your profile, a previous copy or this session.

Profile PDFs and sources are unselected in a new meeting. **Include in session** makes a profile PDF available to local search. **Share with Gemini** lets the app send the text of that PDF along with its file name and page number for this session. The count shows how many PDFs have permission. Removing or excluding a PDF clears the permission even if you add it back.

**Choose what stays private in an interview**

In an interview with Gemini Flash, open **Sources and attachments → What stays private**. Your notes appear sentence by sentence, with what Gemini marked as private. Click a sentence to hide it or tell it again. To hide only a part, select it with the mouse and click **Keep this private**. **Changed by you** undoes your change. **Only what is hidden** leaves in view what will not be told. With the keyboard, move with the arrow keys and press Enter or Space.

When the screen opens, Gemini reads the authorized notes that are missing. You can mark sentences in the meantime. If it cannot read them, a notice offers **Try again now**. Choose the model that reads them in **Model that reads the notes**, during setup or in **Assistant options**. The one for new interviews is in **Settings → Assistant**. **Gemini 3.5 Flash-Lite** is the recommended one. **Gemini 4 Hydrogen** misses fewer private sentences, but takes longer and has fewer free readings a day. If it is unavailable, Flash-Lite reads and the screen tells you. You can change the model at any time without interrupting the answers. The marks of the one you choose count and, while it reads, the ones that were there. Your changes are saved on this Mac, for that interview only, and apply from the next answer. If you hide something while an answer is being prepared, that request is canceled and you can repeat it. If you later change in Obsidian a sentence that you hid, the screen tells you to hide it again. Gemini only gets excerpts of the previous session and the Obsidian notes if you chose **No, only excerpts** when you set up the interview. Check them yourself on this screen.

With a session open, **This session** shows its provider, models and Gemini permissions. Counts show how many items you authorized, even before the first request. Audio devices are visible until the session ends. Settings opens **Audio** when changes are pending or a track needs reconnecting. Check **This session** for the devices still selected. **Assistant** distinguishes the session model, pending edits and the model for new meetings.

In the floating window, the transcript and reply start side by side at equal widths. Both use the same text size, weight and line spacing. The top bar keeps Reply, capture, pause and end within reach. With the assistant open, its selector shows the provider and the bar shows the channel or an outstanding permission. Closing the assistant brings the provider back to the bar.

The library shows how many meetings match your search and how many sessions each meeting contains. It groups sessions that share the same setup and gives you access to Calendar. Each row has buttons with tooltips to set up another session or delete that one. **Settings** sits beside **New meeting**. From a saved session, **Meetings** takes you back to the library. Session setup has two steps. In **Details**, choose a profile, name, context, and PDFs. In **Settings**, choose a language, local transcriber, and provider, and decide whether to turn on Auto-Answer or save WAV tracks. The model selector marks Parakeet Ultra as **Recommended** for **Spanish and English**, and Whisper Turbo for **Spanish only** or **English only**. When you change the language, the recommended engine is selected unless you picked a model manually. **Settings → Transcription** shows the recommendation for the current session language. Ultra detects the language on both tracks. Turbo supports a fixed language in single-language sessions.

During a call, **Float** switches to a frameless, translucent window. On macOS, you can click its controls while the call app keeps keyboard focus. Drag from an empty part of the top bar or use the arrow keys on its handle. Drag the left corners to resize. With a panel open, you can adjust the width and height. With only the bar visible, you set the width and its height adapts to the controls. **View** contains **Pin**, the latest-turn strip, background opacity and **Settings**. Use the lightbulb to open **Assistant** or the captions icon to open **Transcript**. Both panels open when you first switch to the floating view. During that session, the window remembers which panels you left open, its width and its last height with panels. It fits those dimensions to the display. **Search** and **Type** open the full window and focus the corresponding field.

**Settings → Window & language → Hide when sharing the screen** requests exclusion from captures, including in **Float**. It is on by default and the app remembers your choice. The presenting app controls what it captures. [Screen-sharing checks](screen-sharing.en.md).

Each audio track has its own icon. A filled dot shows that the track is connected. The bars light up with the incoming audio level. **Connecting** and **No signal** appear beside the track indicator. To change the microphone or remote source within the same meeting, use **Settings → Audio → Apply audio changes**. If you close Settings, the pending selection stays available until you apply it, discard it, or end capture. **Use default devices** restores the system selection. If transcription fails on one track, **Retry** restarts it while capture and permitted WAV recording continue.

The **Transcript** and **Assistant** controls follow the panel order and indicate which panels are open. In **View**, use Tab and Shift+Tab to move between controls and Escape to return to the button. If transcription fails, use the retry arrow for the affected track.

## Reply during a call

**Reply ⌘↩** targets the remote turn shown in the bar, identified by its timestamp. For a partial caption, it waits up to 15 seconds for that same turn to be confirmed. Press **Cancel** or repeat the shortcut to stop waiting. If the caption is discarded, choose another turn in the transcript. When only the microphone has picked up speech, the global action waits for remote speech.

Every confirmed turn in a live meeting has two actions. **Suggest reply** (speech bubble with arrow) uses that turn and nearby earlier turns to find relevant sources and propose a reply. **Edit turn** (pencil) opens a form to correct the text, speaker, or classification for the minutes. The citation numbers in a reply open the source. **Back to suggestion** restores the request and search you had open. **Settings → Window & language → Floating background opacity** changes the background of the bar and panels from 32% to 100%.

**Clarify** asks for a single question to help resolve a doubt about that turn. **Compare** appears when indexed notes or code are available to the selected provider. It asks for the request, what project evidence supports, and what remains undecided. Check the citation numbers to verify the sources. A warning appears if a cited transcript turn changes.

During a call, open **Earlier** to read earlier suggestions without new arrivals moving your place. **Save for review** bookmarks a suggestion in local history. Open **Review and deliver → Topics** or **Interview** to read it. Bookmarked suggestions stay out of the minutes, tickets and brief. Click the bookmark again in Assistant to remove it.

If your latest manual request fails, **Retry** asks for a reply to the same question or turn. You can switch providers first. An interrupted answer is saved only if it completes.

If another question arrives while the assistant is busy, **Not answered** keeps it in the open session so you can request a reply or dismiss it. The app avoids sending it in the background. Explicit corrections or withdrawals can cancel the corresponding suggestion.

When Auto-Answer detects a valid question and the available context does not support a verifiable answer, **Assistant** keeps the question with **No answer**. **Retry** asks the same question again and can use nearby confirmed clarifications from later turns. The card remains available when you reopen the meeting from the library.

When a retry produces a supported response, the original card shows **Answered on retry** with a **View answer** button. **Details** counts the passages sent to the provider from the transcript, PDFs, screenshots, notes, and repositories, and lists the files consulted, cited ones first. It also distinguishes a failed index lookup from a partial search timeout. Citation numbers open the sources used in the response.

In **Settings → Assistant → Answer length**, choose **Brief**, **Standard**, or **Detailed**. **Standard** is the default. The change is saved and takes effect on the next request, including during a call. In responses about architecture, code, or debugging, **Suggested wording** marks the proposed solution. **Detailed** gives it room to explain the technical approach, its risks, and how to assess it with the team.

**Sources and attachments** distinguishes linked local sources from those available to the current provider. The count updates when you switch providers or indexing finishes. When reusing a setup, **Apply permissions from the previous session** restores the cloud permissions previously approved for copied sources so you can review them before creating the session.

Click **End** twice to finish. **Confirm end** stays in place for five seconds, even at 510 px. You can enable, mute, and resume Auto-Answer from the bar even if the latest-turn strip is hidden. The bar shows the destination even with both panels closed. Click the provider name to review permissions. **Auto waiting** signals a block. Allow audio in **Assistant options** to use Gemini Live, or choose Gemini Flash for text. Live can include up to 12 seconds of recent audio with typed and automatic questions during capture. Manual requests about a specific turn use text. Changing providers or models cancels pending requests without resending them. The bar indicates when privacy is off. An amber notice appears below a response if it lacks a verifiable citation, the provider cut it short, or search was incomplete.

## Return to a meeting

Click a meeting heading to expand or collapse its sessions. Groups start collapsed, show the session count and the date of the latest one, and remember your choice. Searching by name or description opens groups with matching sessions. Clearing the search restores the previous view. Use the row icons to set up another session or delete one. While searching, each group keeps its title and shows matches against the total number of sessions. Calendar groups events by day and lets you continue without an event. A recurring series uses the same group for multiple dates, and you can open a session that already exists for a specific occurrence. **Edit model** lets you change the answer model. You can download the voice model during setup.

When you review a turn, the text and speaker are at hand. The minutes fields start collapsed. **Save correction** lets you change the text or speaker without approving the classification. To approve it, click **Confirm classification**. **Review and deliver** brings topics and the summary together. **Summary** lets you restore the previous draft and offers **Save PDF**, **Save Markdown**, and **Save note to folder** under **Export**. Click **Prepare delivery** to open **Meeting deliverables**. During capture, use **Deliverables**. The dialog keeps the same size when you switch documents or toggle Markdown. The content scrolls inside the dialog. Use the arrow keys to switch tabs. **Copy Markdown**, **Save all four**, and publishing use the same snapshot. During capture, **Refresh snapshot** adds newly confirmed turns. After saving, you can open the folder in Finder. Before publishing to the private server, the app lists the files and tells you who can access them with the read credential. [Review and save a summary](whisperbuddy.en.md#generate-and-save-a-meeting-summary).

| Shortcut | Action |
| --- | --- |
| ⌘↩ | Request a reply to the indicated remote turn. A partial caption waits for confirmation. Works during capture, even when Meet is in front and Auto-Answer is muted. macOS releases the shortcut when you pause or end capture. |
| ↩ | Send the question you typed in Assistant. |
| ⌘⇧↩ | Open the macOS picker during capture, even when another app is in front. WhisperBuddy attaches the screenshot after you confirm it in the preview. OCR runs on your Mac. To send the recognized text to a remote provider, grant permission from the screenshot attachment. |
| ⌘⇧J | Toggle Assistant and split view when WhisperBuddy has focus. |

Pausing or ending capture releases the global **Capture** shortcut. If another app uses the shortcut, click the button or use it while WhisperBuddy is in front. The macOS picker can bring WhisperBuddy forward while you select what to capture.

The interface uses charcoal surfaces, warm text, and lavender for selection and primary actions. Amber indicates capture issues. Coral marks recording and ending a meeting. The app bundles Instrument Sans under the SIL Open Font License. It keeps focus visible, provides accessible labels, and reduces transitions when reduced motion is enabled. [Font license](licenses/instrument-sans-OFL.txt).

Generate fresh screenshots with the [interface test](validation.en.md#interface-with-fictitious-data).
