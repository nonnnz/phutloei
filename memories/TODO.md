# To do

First:

- [ ] Dictate on real Windows and Intel Mac computers, with a real microphone
- [ ] Measure on a mid-range laptop, then decide again on the default model
- [ ] Test typing in Chrome, VS Code, LINE, Slack, Word and terminals. List what fails
- [ ] Signing: update key, Apple Developer ID, Windows certificate

Then:

- [ ] Remove the zbus exception in `scripts/audit_rust.sh` when Tauri and keyring move to zbus 6.9 or later
- [ ] Better technical terms: evaluate hotword boosting or a small correction step
- [ ] Vocabulary per app
- [ ] Typhoon as a true streaming model. PyThaiASR runs it per phrase today
- [ ] GPU build. The setting exists in the protocol, but only the CPU runtime is packaged
