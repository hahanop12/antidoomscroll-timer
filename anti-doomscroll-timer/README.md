# Anti-Doomscroll Timer: source

See the [main README](../README.md) for installation and usage.

| Folder | Content |
| --- | --- |
| `desktop/` | Tauri 2 app: Rust core in `src-tauri/`, TypeScript UI in `src/` |
| `host/` | `adt-host`, the native-messaging host that forwards URLs to the app |
| `browser-extension/` | Extension for Chromium browsers, Firefox and Safari (TypeScript) |
| `safari/` | Safari handler (Swift) that the macOS app carries as an .appex |
| `assets/` | Source icon |

How to test: [TESTING.md](TESTING.md).
