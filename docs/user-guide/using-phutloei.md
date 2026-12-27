# Using Phutloei

## Shortcuts

| Action | Default |
| --- | --- |
| Start or stop dictation | Ctrl + Alt + Space |
| Finish the current phrase now | Ctrl + Alt + Enter |
| Cancel dictation | Ctrl + Alt + Esc |

On a Mac, Alt is the Option key. Change these in **Settings, Shortcuts**, where you can also switch to
hold-to-talk and add shortcuts for copying, inserting or translating the last transcript. If another app
already uses a combination, Settings says so next to it.

### Mouse buttons

Click a shortcut in Settings and press the back, forward or wheel button instead of a key. You can hold Ctrl, Alt
or Shift with it. While a button is assigned, it does nothing in other apps. Clear the shortcut to get it back.
The left and right buttons cannot be used.

- On a Mac this needs the Accessibility permission.
- On Windows it does not work while a program that runs as administrator is in front.
- If nothing happens when you press the button, mouse software such as Logi Options+ may have changed it. Set it
  back to its normal function there, or let that software press a Phutloei shortcut or run `phutloei --toggle`.

## While you dictate

- The bar shows the phrase being heard. It can still change, so it is not typed yet.
- When you pause, the phrase is typed and does not change again.
- If you move to another window, typing waits. Go back to the same field and it continues. If you stop
  first, the text that was not typed goes to the clipboard.
- Text is always a single line and Enter is never pressed, so a chat message is never sent for you.
- After Cancel, phrases already typed stay. The rest of the audio is dropped.

If phrases are cut too early, raise **Settings, Audio, Pause before a phrase is typed**.

## The wheel

It opens near the pointer when you stop and closes after 3 seconds. Resting the pointer on it keeps it open.

| Place | Action |
| --- | --- |
| Top | Copy the transcript |
| Right | Translate to English |
| Bottom | Open in Google Translate |
| Left | Edit the transcript |
| Centre, Esc or a click elsewhere | Close |

Ctrl + Alt + arrow keys move between actions and Ctrl + Alt + Enter chooses. Plain Esc closes the wheel, so
for those 3 seconds the app underneath does not receive Esc. You can use a list instead of a wheel, reorder
the actions or turn the menu off.

## Translation

**Translate to English** works offline after you download the OPUS model. It is quick but basic, and it can
handle slang and long sentences badly. If you run [Ollama](https://ollama.com) or another server with an
OpenAI-compatible API, choose it under **Settings, Models, Translate with**. Servers on other computers stay
blocked until you allow them in **Privacy**.

**Google Translate** opens the public website with your text in the address. Google receives the text, so
Phutloei asks first.

## Vocabulary

Speech models often write technical words the way they sound. Vocabulary packs replace known sound-alikes,
such as โพสเกรส with PostgreSQL. Add your own under **Settings, Text, Your words**. This is a replacement
after recognition. It does not make the model listen for the word.

## Updates

Use **Settings, General, Updates, Check now**. If there is a new version, the button installs it and restarts
Phutloei. Turn on **Check when Phutloei starts** to be told about new versions. Checking contacts GitHub. An update
is installed only if it is signed with the project's key. Version 0.1.0 cannot update itself, so install over it.

## When something goes wrong

| Problem | Try |
| --- | --- |
| Nothing is typed on a Mac | Allow Phutloei under Privacy & Security, Accessibility |
| Characters are missing in one app | Settings, General, Typing method: Paste |
| Nothing is typed in an administrator window | Expected on Windows. Paste from the clipboard |
| "No speech was recognised" | Settings, Audio: test the microphone, lower the speech threshold |
| The first phrase takes long | Settings, Models: load the model at start |

With **Paste**, Phutloei puts text on the clipboard for a moment and then puts back the text or image that was
there. Copied files and formatting are lost. Some apps, remote desktops and games refuse simulated input. Use copy-only mode for those.
