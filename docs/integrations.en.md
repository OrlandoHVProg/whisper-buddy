# PDFs, Calendar, and screenshots on macOS

[Español](integrations.md)

## Add a PDF

Open a meeting and choose **Meeting PDF** or **Profile PDF** under **Sources and attachments**. A meeting PDF is available to that session. A profile PDF can be retrieved in meetings that use that profile. During setup, clear **Include in this session** to exclude that PDF from searches and requests for this session. Other meetings keep access.

Choose **Allow Gemini excerpts in this session** for each PDF that Gemini can use. You can also change the **Gemini** checkbox in **Sources and attachments**. Permission is saved per PDF and session, even for profile PDFs. PDFs from before version 0.1.48 and new copies start with local access only.

PDFKit reads the text layer of each page. Vision runs local OCR for English and Spanish scans, including pages with a short selectable header or footer. Physical page numbers start at 1. Files must open without a password and are limited to 50 MiB and 500 pages. If an earlier import missed text, add the original PDF again. Existing citations keep their old copy.

In **Interview**, add the résumé, job posting and practice notes as separate PDFs. Use descriptive filenames without personal details. Allow only the documents you want Gemini to use. Permission covers text excerpts, filename without its directory and page number. Try asking “Which requirements does my résumé support, and what remains unproven?” Check both pages before quoting a number. A practice example in the first person can sound like real experience. [Interview PDF retrieval](pdf-retrieval.en.md).

Search can return up to three passages. If the app cannot verify a fact locally, check the page, the session permission and the wording of the question. A missing excerpt does not prove that the document omits the fact.

## Choose a calendar event

1. Click **Choose from Calendar** in the library or during meeting setup. If read access is still pending, the picker requests macOS permission when it opens.
2. If you already declined access, click **Open Calendar Settings** and grant WhisperBuddy access. The picker refreshes when you return. **Check again** refreshes it from the dialog.
3. Choose an event. WhisperBuddy uses its title and time to set up the meeting.

WhisperBuddy uses EventKit with the calendars already configured in macOS. It reads the title, start, end, and calendar. It identifies the series and original date of each occurrence when EventKit provides those keys. You can open the session for an occurrence or set up another one in the same meeting group. You can also set up a meeting without picking an event. The integration uses read-only access to events.

The signed package with hardened runtime includes `com.apple.security.personal-information.calendars`. The app declares its permission prompt text in `NSCalendarsFullAccessUsageDescription`. [Accessing the EventKit event store](https://developer.apple.com/documentation/eventkit/accessing-the-event-store).

## Attach a screenshot

During a meeting, click **Capture**. From meeting history, open **Sources and attachments → Take screenshot**. Choose a window or screen in the macOS picker. Review the PNG, which has a maximum of 1280 pixels on its longest side, and click **Attach to this meeting**. If images are already attached, keep **Add without replacing** or choose which screenshot to replace.

**View attached screenshot** shows the timestamp and text recognized with Vision. The assistant and search can cite the relevant text. Keep the text on your Mac by leaving **Allow sending the text to the remote provider** off for that attachment. The image stays local. **Remove screenshot** invalidates citations to that image. Other screenshots keep their citations and permissions. A replacement needs its own permission. If OCR fails, you can still view the image and retry with **Recognize text**.

## Validation

Run this test on an Apple Silicon Mac with Xcode.

```sh
bash scripts/test-whisperbuddy-integrations.sh
```

The test generates sample PDFs with text, images, selectable margins and blank pages, then runs the native PDFKit and Vision integrations. It also checks how the app encodes a test PNG and converts an EventKit event without saving it. The script prints the duration of each case in milliseconds. Pass a new directory as an argument to keep the PDFs for import from the packaged app.

To check the entitlement in the package signature, pass the path to the built app when running the test.

```sh
WHISPERBUDDY_TEST_APP="$PWD/src-tauri/target/release/bundle/macos/WhisperBuddy.app" \
  bash scripts/test-whisperbuddy-integrations.sh
```

With Vite running on `127.0.0.1:5173` and Chrome installed, test the interface with sample calendar entries, documents, and screenshots.

```sh
uv run --python 3.12 --with playwright==1.61.0 python scripts/test-whisperbuddy-ui.py /path/to/schedule.json
```

Generate the manifest with `scripts/whisperbuddy-call-fixture.py`. The test follows the 50-minute virtual agenda in a browser with a simulated Tauri bridge.

### Calendar in an isolated account

Use a local macOS account or a test virtual machine without synced calendar accounts. In Calendar, create an **On My Mac** calendar named **WhisperBuddy Test**. Add one event named **WB test · Sample Calendar** that starts within the next hour. Leave guests, location, notes, and video conferencing blank.

In the packaged app, click **Choose from Calendar** and grant Calendar permission when prompted. Verify the list includes the sample event. Select it and check the title, time, and calendar in **New meeting**. Click **Continue → Create meeting** and verify the resulting meeting uses the event title. Record the time from approving access to seeing the list, and from picking the event to seeing the form.

EventKit requires full access to read events. The permission covers the active account's calendars even when this test uses a local calendar. Testing real events requires an isolated account or explicit permission from the account owner. [EventKit access levels](https://developer.apple.com/documentation/eventkit/accessing-the-event-store).

### Select and attach a test window

Open the test window from a terminal. The command keeps running until you close that window.

```sh
bash scripts/test-whisperbuddy-screenshot-native.sh --show-window
```

1. In a sample WhisperBuddy meeting, click **Capture** or **Sources and attachments → Take screenshot**.
2. In the macOS picker, choose only **WhisperBuddy Screenshot Fixture**. If the picker suggests a different window or an entire screen, open the list of all windows and find the test window by title.
3. Verify that **Screenshot preview** shows the red background and sample text. Record the time from confirming the picker to seeing the preview.
4. Click **Attach to this meeting**. Open **View attached screenshot**, then reopen the meeting from the library and verify the attachment persists.
5. Repeat and press Escape in the picker. On a third run, click **Discard** in the preview. Check that the previous attachment is still available.

The ScreenCaptureKit picker authorizes the selected content. WhisperBuddy takes one frame from that content and closes the capture. The external test window uses this selection permission. [macOS capture picker](https://developer.apple.com/videos/play/wwdc2023/10053/?time=1475) · [0.1.43 validation](validacion-mac-0.1.43.en.md).

Apple references for [PDFKit](https://developer.apple.com/documentation/pdfkit), [Vision OCR](https://developer.apple.com/documentation/vision/recognizing-text-in-images), [Calendar access](https://developer.apple.com/documentation/technotes/tn3152-migrating-to-the-latest-calendar-access-levels), and [screen selection](https://developer.apple.com/documentation/screencapturekit/sccontentsharingpicker).
