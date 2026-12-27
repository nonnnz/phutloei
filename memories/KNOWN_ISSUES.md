# Known issues

## Not tested

- **Windows.** CI compiles, installs, starts and uninstalls it. Typing, focus checks, password detection and the
  windows have never been used by a person.
- **Intel Macs.** Same as Windows: built and started in CI only.
- **A real microphone, and pressing the global shortcut by hand.** Tests used speech from a file and the
  `--toggle` command.
- **Other apps.** Typing was tested only in a native macOS text field. Browsers, Electron apps, Office and
  terminals are untested.
- **Wheel by hand.** Hovering, clicking, screen edges and several monitors have unit tests for the geometry only.
- **Mouse buttons on Windows.** CI presses them through Windows and checks the hook. No real mouse was used.
- **An update from inside the app.** Signatures are checked, but no installed copy has updated itself yet.

## Recognition

- English technical terms are often wrong: FastAPI and PostgreSQL inside Thai came out as "fast rp" and
  "po sucker SQL". In the synthetic benchmark 5 of 11 terms were right with every model.
- The default VISAI CTC model drops the opening "สวัสดีครับ" in our test recording. Paxa keeps it. It is a
  synthetic voice, so check with real speech.
- Typhoon and Lomasub show text only when a phrase ends.
- Offline translation is basic.

## Platform

- Installers are unsigned, so both systems warn. macOS may forget the Accessibility permission after an update.
- Windows does not allow typing into programs that run as administrator.
- While the wheel is open, Esc goes to the wheel and not to the app underneath.
- Paste mode puts back text or an image. Copied files and formatting are lost.

## Not built

- Hotword boosting, vocabulary per app, models outside the catalog, and a GPU build.
