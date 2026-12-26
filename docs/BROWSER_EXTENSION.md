# Browser Extension & Native Messaging Protocol

The Chromium (`extensions/chromium`) and Firefox (`extensions/firefox`) extensions share core domain normalization, exception matching, and Native Messaging protocol logic in `extensions/shared`, treating the Rust backend as the sole authority for rules and thresholds.

## Transport

Browser -> Native Messaging (4-byte little-endian length prefix + UTF-8 JSON on stdin/stdout) -> `tabbit-nm-host` (`binaries/native-messaging-host`) -> Local IPC (`\\.\pipe\tabbit-ipc` on Windows, `~/Library/Application Support/Tabbit/tabbit.sock` on macOS) -> Tabbit Rust backend (`apps/desktop/src-tauri/src/browser/mod.rs`).

## Building & Loading Unpacked Extensions

```bash
npm run build:extensions
```

- **Chrome / Edge:** Open `chrome://extensions` (or `edge://extensions`), enable **Developer mode**, click **Load unpacked**, and select `extensions/chromium`. Copy the generated Extension ID into Tabbit's **Websites** tab and click **Register Native Host**.
- **Firefox:** Open `about:debugging#/runtime/this-firefox`, click **Load Temporary Add-on...**, and select `extensions/firefox/manifest.json` (`tabbit@tabbit.desktop`).

## Message Envelope

```json
{
  "version": 1,
  "id": "uuid",
  "timestamp": "2026-12-24T00:00:00Z",
  "type": "TAB_ACTIVE",
  "payload": {}
}
```

- **Extension -> Backend:** `HELLO`, `TAB_ACTIVE`, `NAVIGATION`, `BROWSER_IDLE`, `BROWSER_FOCUS_CHANGED`, `HEARTBEAT`, `OVERRIDE_REQUEST`
- **Backend -> Extension:** `RULES_SYNC`, `INTERVENTION_COMMAND`, `ACK`, `ERROR`

## Privacy

- Extract and transmit normalized domains only (`extractTrackableDomain`), ignoring `chrome://`, `about:`, `edge://`, `moz-extension://`, and `file://` URLs.
- Never collect page contents, form inputs, or passwords.
- Validate all incoming extension messages in Rust as untrusted input (`parse_and_validate_envelope`, max 64 KB line, strict domain validation).
