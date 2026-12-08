# Anti-Doomscroll Timer

**Anti-Doomscroll Timer** helps you stop endless scrolling through YouTube Shorts and Instagram Reels. A small desktop app counts the Shorts and Reels you watch and keeps the time. When your time or video limit is reached, it closes your browsers and, if you want, puts the computer to sleep.

It runs on **Windows, macOS and Linux**. The browser extension works in **Chrome, Edge, Brave, Opera, Firefox and Safari**. All browsers share **one limit**: they all report to the same app.

---

## ⏱️ Features

- **Time and video limit**: for example 15 minutes or 5 videos, whichever comes first. A video limit of 0 means time only.
- **Last-video warning**: when you reach the video limit, the app shows "Last video!" in orange. You can finish that video; the next one ends the session.
- **Actions at the end**: close the browsers, then put the computer to sleep (each can be switched off).
- **One limit for all browsers**: Chrome, Edge, Brave, Opera and Firefox all count towards the same session.
- **Only Shorts and Reels count**: YouTube `/shorts/…`, Instagram `/reel/…` and `/reels/…`. Normal YouTube videos do not count. Watching the same Short twice counts once.
- **Five languages**: English, Deutsch, Français, 中文, Русский. Light, dark or system theme.
- **Runs in the tray / menu bar** and can start at login (switch it off in the settings).
- **Private**: everything stays on your computer. The extension talks only to the app on your machine; nothing is sent to the internet.

---

## 📥 Installation

Download the files for your system from the [Releases page](https://github.com/hahanop12/antidoomscroll-timer/releases):

| System | File |
|---|---|
| Windows 10/11 | `…_x64-setup.exe` or `…_x64_en-US.msi` |
| macOS 11 or later (Apple Silicon and Intel) | `…_universal.dmg` |
| Linux (Debian, Ubuntu, Mint, …) | `…_amd64.deb` |
| Linux (other) | `…_amd64.AppImage` |
| Browser extension | `anti-doomscroll-timer-chromium-….zip` and `anti-doomscroll-timer-firefox-….zip` |

Install the app first, start it once, then install the extension. At every start the app registers itself with your browsers, so there is no setup script to run. A browser that was installed later is picked up at the next app start.

### Windows

1. Run the setup `.exe` (or the `.msi`).
2. The app is not signed yet, so Windows SmartScreen may show "Windows protected your PC". Click **More info → Run anyway**.
3. The app starts in the tray (bottom right, maybe behind the **^** arrow). Closing the window keeps it running there; use **Quit** in the tray menu to end it.

### macOS

1. Open the `.dmg` and drag **Anti-Doomscroll Timer** into **Applications**. Start it from there, not from the disk image: the browsers start the helper `adt-host` from where the app lies.
2. The app is not signed yet, so macOS says it "cannot be opened" or "is damaged". Open **System Settings → Privacy & Security** and click **Open Anyway** next to the app's name, or right-click the app in Finder and choose **Open**. If macOS still refuses, run this once in Terminal:

   ```bash
   xattr -dr com.apple.quarantine "/Applications/Anti-Doomscroll Timer.app"
   ```

3. The first time a limit closes your browsers, macOS asks whether Anti-Doomscroll Timer may control each browser. Click **OK**. If you decline, the app still closes the browsers, just less gently (they may offer to restore tabs at the next start). You can change this later in **System Settings → Privacy & Security → Automation**.
4. The timer appears next to the icon in the menu bar while it runs.

### Linux

- **.deb**: `sudo apt install ./anti-doomscroll-timer_…_amd64.deb`
- **AppImage**: `chmod +x Anti-Doomscroll*.AppImage` and run it. The app copies its helper to `~/.local/share/com.antidoomscroll.timer/` so the browsers can still find it after the AppImage is closed.
- The tray icon needs a desktop with tray support (on GNOME: the "AppIndicator" extension).
- "Sleep" uses `systemctl suspend`, which most desktops allow without a password.
- Browsers installed as **Snap or Flatpak** keep extensions from starting programs on your computer. Use the `.deb`/`.rpm` version of your browser, or the official repository of Chrome, Edge, Brave or Firefox.

---

## 🧩 Browser extension

The extension is not in the browser stores yet, so it is installed by hand. Unzip the matching ZIP into a folder that stays where it is (for example `Documents/anti-doomscroll-extension`).

### Chrome, Edge, Brave, Opera (Chromium ZIP)

1. Open the extensions page: `chrome://extensions`, `edge://extensions`, `brave://extensions` or `opera://extensions`.
2. Switch on **Developer mode**.
3. Click **Load unpacked** and pick the unzipped folder.
4. The extension ID must be `cmolabkbegnfbomhhbalopppbicghidb`; the app only accepts this ID.

Chrome may show a warning about developer-mode extensions at start. That is expected for extensions outside the store.

### Firefox (Firefox ZIP)

Firefox only keeps add-ons that Mozilla has signed. Until the add-on is on addons.mozilla.org:

- **Try it**: open `about:debugging#/runtime/this-firefox`, click **Load Temporary Add-on…** and pick `manifest.json` in the unzipped folder. It stays until Firefox is closed.
- **Keep it** (Firefox Developer Edition, Nightly or ESR only): set `xpinstall.signatures.required` to `false` in `about:config`, then install the ZIP via **about:addons → ⚙ → Install Add-on From File…**.

### Safari

The Safari extension comes with the macOS app; there is nothing extra to download. Because the app is not signed with an Apple Developer account, Safari only loads the extension while unsigned extensions are allowed:

1. Install the app and open it once.
2. In Safari, open **Settings → Advanced** and turn on **Show features for web developers**.
3. Open **Settings → Developer** and turn on **Allow unsigned extensions** (asks for your password).
4. Open **Settings → Extensions**, turn on **Anti-Doomscroll Timer**, and allow it on **youtube.com** and **instagram.com** (or "Always allow on every website").

Safari turns **Allow unsigned extensions** off every time it quits, so repeat step 3 after each Safari restart. This goes away once the app is signed and notarized.

In Safari the extension does not use `adt-host`: it talks to a small handler inside the app (`Contents/PlugIns/AntiDoomscrollTimerSafari.appex`), which sends the same `{"url": "…"}` line to the app.

---

## 🚀 Usage

1. Click **⚙** to set the time limit, the video limit and what happens at the end.
2. Click **Start Timer** and open Shorts or Reels in any browser with the extension.
3. The counter shows `watched / limit`. At the last allowed video it turns orange ("Last video!").
4. When the time runs out or you scroll past the last video, the app shows a red message and, after half a second, closes the browsers and then puts the computer to sleep (as set).
5. **Stop** ends the session without any action.

The settings are saved here:

| System | Folder |
|---|---|
| Windows | `%APPDATA%\com.antidoomscroll.timer\config.json` |
| macOS | `~/Library/Application Support/com.antidoomscroll.timer/config.json` |
| Linux | `~/.config/com.antidoomscroll.timer/config.json` |

---

## ⚙️ How it works

```
Browser extension (TypeScript) ──native messaging──> adt-host (Rust) ──TCP 127.0.0.1:9005──> desktop app (Tauri: Rust + TypeScript)
```

- The **extension** watches the address of YouTube and Instagram tabs. For every new Short or Reel it sends the address (without query) to `adt-host`.
- **adt-host** is a tiny program that the browser starts. It passes each address on to the app as one JSON line, `{"url": "…"}`, and drops it if the app is not running.
- In **Safari**, the extension sends the address to its handler inside the macOS app instead (Swift, `safari/`), which forwards the same line.
- The **app** listens only on `127.0.0.1:9005` (your own computer), runs the timer and the actions, and writes the native-messaging registration for every browser at each start:
  - Windows: registry keys under `HKEY_CURRENT_USER\Software\…\NativeMessagingHosts` for Chrome, Chromium, Edge, Brave and Firefox.
  - macOS: `~/Library/Application Support/<browser>/NativeMessagingHosts/` and `~/Library/Application Support/Mozilla/NativeMessagingHosts/`.
  - Linux: `~/.config/<browser>/NativeMessagingHosts/` and `~/.mozilla/native-messaging-hosts/`.

---

## 🛠️ Building from source

You need [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 22 or later and, on Linux, the [Tauri system packages](https://v2.tauri.app/start/prerequisites/).

```bash
git clone https://github.com/hahanop12/antidoomscroll-timer.git
cd antidoomscroll-timer/anti-doomscroll-timer

# Desktop app
cd desktop
npm install
npm run tauri dev       # run with live reload
npm run test            # Rust unit tests (app and adt-host)
npm run tauri build     # installers in ../target/release/bundle/

# Browser extension
cd ../browser-extension
npm install
npm test
npm run build           # dist/chromium/, dist/firefox/ and dist/safari/

# Safari handler (macOS, needs Xcode or the Command Line Tools)
node ../safari/build.mjs --test   # tests for the TCP forwarding
node ../safari/build.mjs          # safari/build/AntiDoomscrollTimerSafari.appex
```

On macOS, `npm run tauri build` builds the Safari extension itself and puts it into the app (see `desktop/src-tauri/tauri.macos.conf.json`). `npm run tauri dev` leaves it out.

| Folder | Contents |
|---|---|
| `anti-doomscroll-timer/desktop/` | Tauri app: `src/` is the window (TypeScript), `src-tauri/src/` the core (Rust: timer, settings, TCP server, actions, browser registration) |
| `anti-doomscroll-timer/host/` | `adt-host`, the native-messaging helper (Rust) |
| `anti-doomscroll-timer/browser-extension/` | the extension for all browsers (TypeScript) |
| `anti-doomscroll-timer/safari/` | Safari's native handler (Swift) and its build script; no Xcode project needed |
| `.github/workflows/build.yml` | builds Windows, macOS, Linux and the extension ZIPs; a `v*` tag creates a draft release |

[`TESTING.md`](anti-doomscroll-timer/TESTING.md) lists the tests and what has been tested on which system.

The Chromium extension ID comes from the public `key` in `browser-extension/src/manifest.base.json`. Its private key is not in the repository; it is only needed to pack a `.crx` file, not for "Load unpacked" or for the Chrome Web Store.

### Code signing (not done yet)

Nothing is signed by a publisher yet, which is why the installation steps above need workarounds. What signing would take:

- **macOS**: an Apple Developer account. Put the "Developer ID Application" identity into `signingIdentity` in `desktop/src-tauri/tauri.macos.conf.json` (today `"-"`, ad hoc), set `hardenedRuntime` to `true`, and notarize (tauri-action reads `APPLE_*` secrets). `Entitlements.plist` already allows the Apple Events that "Close browsers" needs. `safari/build.mjs` must then sign the extension with the same identity. After that Gatekeeper opens the app normally and Safari loads the extension without "Allow unsigned extensions".
- **Windows**: an Authenticode certificate, set up in `bundle.windows` of `tauri.conf.json`; until the certificate has a reputation, SmartScreen may still warn.
- **Firefox**: upload the Firefox ZIP to addons.mozilla.org (listed, or unlisted for self-distribution) to get it signed.

---

## 🔧 Troubleshooting

- **The counter does not move**: the app must be running (tray or menu bar) and the timer started. Then check the extension's ID (see above) and restart the browser once after installing the app.
- **"Port 9005 is already in use"**: another program uses that port. Close it, or end an old copy of the Python version of this app.
- **Moved the app?** Start it once from its new place; it updates the browser registration.
- **Windows/macOS warnings at install**: the app is not code-signed yet (see the installation steps above).

---

## ✍️ Credits & Contributors

- **Konsti** — Lead Developer / Original Creator
- **Antigravity** — AI Coding Assistant (by Google DeepMind)
- **Claude** — AI Coding Assistant (by Anthropic), Tauri rewrite
- **Built with**: [Tauri](https://tauri.app), [sysinfo](https://crates.io/crates/sysinfo), [esbuild](https://esbuild.github.io), [Vite](https://vite.dev).

Version 1 (Python, Windows only) is in the Git history before the `tauri-rewrite` branch.

---

## 📄 License & Usage

Copyright (c) 2026 Konsti

This project is licensed under the [Creative Commons Attribution-ShareAlike 4.0 International License (CC BY-SA 4.0)](https://creativecommons.org/licenses/by-sa/4.0/) - see the [LICENSE](LICENSE) file for details.

### What this means:
- **Commercial Use:** Permitted.
- **Modification & Distribution:** You can freely fork, change, and share this software.
- **Attribution:** You must credit **Konsti**, link to the license and indicate if you made changes.
- **ShareAlike:** If you remix, transform, or build upon this software, you must distribute your contributions under the same license (or a license Creative Commons lists as compatible).

This is a summary only; the license text is authoritative.
