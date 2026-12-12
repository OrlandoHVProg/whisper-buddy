# Share your screen with WhisperBuddy on macOS

[Español](screen-sharing.md)

**Settings → Window & language → Hide when sharing the screen** is on by default. WhisperBuddy asks macOS to exclude its main and floating views, which share a single system window. You can change this setting during a meeting while transcription continues. The app remembers your choice after you quit. The effect also depends on the capture path macOS or the presenting app uses.

| Situation | What to do |
| --- | --- |
| Meet sharing a tab or window | In **Present now**, choose the tab or window you want to show. To show WhisperBuddy, turn off **Hide when sharing the screen** and select its window or the display showing it. |
| Meet sharing the entire screen | With **Hide when sharing the screen** on, WhisperBuddy requests exclusion. Check from a second participant's view before relying on that capture path. |
| macOS screenshot | Press `⇧⌘4`, then Space to capture a specific window. Turn off **Hide when sharing the screen** to show WhisperBuddy in an area or full-screen screenshot that includes its window. |
| WhisperBuddy **Capture** button | With **Hide when sharing the screen** on, the app's picker leaves WhisperBuddy out of the eligible windows. If you choose the full screen, check the preview. |

[Meet presentation options](https://support.google.com/meet/answer/9308856?hl=en) · [macOS screenshots](https://support.apple.com/en-us/102646) · [Picker exclusions](https://developer.apple.com/documentation/screencapturekit/sccontentsharingpickerconfiguration-swift.struct/excludedbundleids).

## Verify the setting in the packaged app

1. Open WhisperBuddy with **Hide when sharing the screen** on and place a test window with a recognizable background underneath. Keep **Settings** visible.
2. Capture the region where the two windows overlap with `⇧⌘4`. Capture the entire display with `⇧⌘3`. Check whether the test background is visible where the windows overlap.
3. Turn the setting off and repeat both captures. Verify that the WhisperBuddy window appears. Close and reopen the app to check that the setting stays off. Turn it back on and repeat both captures to verify the app is excluded again.

To test Meet, repeat with a sample meeting and a separate recipient. Check tab, window, and full-screen sharing separately. [AppKit](https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.enum/none?language=objc).

## Second-client evidence on macOS 26.6.2

In a Google Meet test with two Chrome 157.0.8103.79 clients, the recipient saw a test background on the entire Retina display. With **Hide when sharing the screen** on, the floating window was excluded. During the same presentation it appeared when the setting was turned off and disappeared when the setting was turned on again. When sharing a single test window, the recipient saw that window in both states. When sharing a tab, the recipient saw only the selected tab even with **Hide when sharing the screen** off. A native screenshot of the Retina display excluded the floating window with the setting on and showed it with the setting off.

The final 0.1.41 build repeated the full-screen check while recording both audio tracks. The second client saw the floating window over the test background when the setting was off. The recipient saw only the background when the setting was turned on during the same presentation.

The results cover these capture paths and versions. Apple advises against relying on the legacy AppKit setting to guarantee exclusion for all capture methods. [Apple documentation](https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.enum/none) · [Test report](validacion-mac-0.1.41.en.md).
