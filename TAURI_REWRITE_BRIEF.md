# Auftrag: Anti-Doomscroll Timer als Tauri-App neu bauen

## Ziel

Baue den Anti-Doomscroll Timer neu, plattformübergreifend für **Windows, macOS und Linux**.
Die Browser-Erweiterung soll in **Chrome, Edge, Brave, Opera, Firefox und Safari** laufen.

- Die Python-App, die Python-Bridge und `setup.py` werden ersetzt durch **eine Tauri-2-App** (Rust + TypeScript).
- Die Browser-Erweiterung wird neu in **TypeScript** geschrieben, aus einer Codebasis für alle Browser.
- Es gibt **ein gemeinsames Limit für alle Browser**: Alle Erweiterungen melden an dieselbe App.

Arbeite auf einem neuen Branch `tauri-rewrite`. Der Nutzer arbeitet auf einem Mac: macOS lokal bauen
und testen, Windows und Linux über GitHub Actions.

## Ausgangslage im Repo

Repo `hahanop12/antidoomscroll-timer`, Code in `anti-doomscroll-timer/`:

| Datei | Was sie heute tut |
|---|---|
| `app/main.py` | Timer, Konfiguration, TCP-Server auf `127.0.0.1:9005`, Aktionen (nur Windows: `taskkill`, PowerShell-Standby) |
| `app/web/` (falls vorhanden) | HTML/CSS/JS-Oberfläche mit Übersetzungen (`i18n.js`). **Als Vorlage für die neue UI nutzen.** |
| `bridge/host.py` | Native-Messaging-Host: liest Nachrichten der Erweiterung über stdin und schickt sie per TCP an die App |
| `extension/` | MV3-Erweiterung (`background.js`), erkennt Shorts/Reels-URLs |
| `setup.py` | Schlüsselpaar für eine feste Extension-ID, Native-Host-Manifeste, Registry-Einträge |

Lies `app/main.py` vollständig, bevor du anfängst. Das Verhalten unten ist daraus abgeleitet und muss erhalten bleiben.

## Verhalten, das erhalten bleiben muss

**Konfiguration** (JSON im App-Konfigurationsordner des Systems, über die Tauri-Path-API, nicht neben der .exe):

| Schlüssel | Werte | Standard |
|---|---|---|
| `language` | `DE`, `EN`, `FR`, `ZH`, `RU` | `EN` |
| `theme` | `light`, `dark`, `system` | `dark` |
| `time_limit` | Minuten, mindestens 1 | `15` |
| `video_limit` | Anzahl, `0` = kein Videolimit | `5` |
| `close_browser` | bool | `true` |
| `standby` | bool | `false` |

Unbekannte Schlüssel und ungültige Werte beim Laden verwerfen.

**Timer:**

1. **Start:** Countdown über `time_limit` Minuten, mit monotoner Uhr. Der Videozähler steht auf 0, die Liste gesehener URLs ist leer.
2. **Zählen:** Eine URL zählt nur, wenn der Timer läuft und sie in diesem Durchlauf neu ist.
3. **Gnadenvideo:** Das Video Nummer `video_limit` darf noch angeschaut werden. Erst Video Nummer `video_limit + 1` löst das Limit aus. Bei `count == limit` zeigt die UI die Warnung „Letztes Video!“ in Warnfarbe.
4. **Ende-Gründe:**
   - `stopped`: manuell gestoppt, keine Aktionen.
   - `time`: Zeit abgelaufen.
   - `limit`: Videolimit überschritten.
5. **Aktionen bei `time` und `limit`:** Erst zeigt die UI die rote Endmeldung. Nach etwa 0,5 s folgt, falls aktiviert, zuerst „Browser schließen“ und dann „Standby“.

**UI:**

- **Dashboard:** Countdown, Zähler „x / y“ und Start/Stop-Button. Dazu der Status (läuft, Warnung, Grund für das Ende).
- **Einstellungen:** Die Felder oben, außerdem Sprache und Theme.
- **Übersetzungen:** Alle Texte in allen 5 Sprachen.

## Zielarchitektur

```
Browser-Erweiterung (TS)  ──Native Messaging──>  adt-host (Rust, kleines Binary)  ──TCP 127.0.0.1:9005──>  Tauri-App (Rust + TS-UI)
Safari-Erweiterung (TS)   ──sendNativeMessage──> Safari-Handler (.appex, Swift)    ──TCP 127.0.0.1:9005──>  Tauri-App
```

Nachrichtenformat überall: eine JSON-Zeile `{"url": "<normalisierte URL>"}\n`.

### Sprachen pro Teil

| Teil | Sprache |
|---|---|
| UI der Desktop-App | TypeScript (Vite, gern ohne Framework oder mit Svelte) |
| Kern der Desktop-App: Timer, Config, TCP-Server, Aktionen, Einrichtung | Rust (Tauri 2) |
| Native-Messaging-Host `adt-host` | Rust, eigenes Binary im selben Cargo-Workspace, mit Tauri als `externalBin` gebündelt |
| Browser-Erweiterung | TypeScript |
| Safari-Brücke | Swift (`SafariWebExtensionHandler` im `.appex`) |
| Build und Release | Tauri-Config, Shell-Skripte, GitHub Actions |

`adt-host` ist bewusst ein eigenes Binary und nicht die Tauri-App in einem Sondermodus. Unter Windows hat
die Tauri-App kein Konsolenfenster (GUI-Subsystem), und die WebView soll nicht bei jeder Nachricht starten.

### Tauri-App (Rust)

- **Single Instance** (`tauri-plugin-single-instance`), **Tray/Menüleisten-Icon**, optional **Autostart** (`tauri-plugin-autostart`).
- **Commands für die UI:** `get_config`, `save_config`, `get_state`, `start`, `stop`.
- **State-Event:** einmal pro Sekunde und bei jeder Änderung, mit `running`, `time_left`, `total_time`, `video_count`, `video_limit`, `result`.
- **TCP-Server:** nur auf `127.0.0.1:9005`. Er nimmt `{"url": ...}`-Zeilen an und gibt sie an die Timer-Logik weiter. Läuft schon eine Instanz, bricht der Start sauber ab.
- **Einrichtung bei jedem Start:** Die App schreibt die Native-Host-Manifeste und, nur unter Windows, die Registry-Einträge, falls sie fehlen oder auf einen falschen Pfad zeigen. Damit entfällt `setup.py`.
- **Aktionen:**
  - **Browser schließen:**
    - *Windows:* Prozesse `chrome.exe`, `msedge.exe`, `firefox.exe`, `opera.exe`, `brave.exe` beenden (Crate `sysinfo`).
    - *macOS:* Erst sanft beenden mit `osascript -e 'tell application "X" to quit'` für Safari, Google Chrome, Microsoft Edge, Firefox, Brave Browser, Opera und Arc. Läuft danach noch etwas, die Prozesse beenden. macOS fragt beim ersten Mal nach der Automation-Berechtigung.
    - *Linux:* Prozesse `chrome`, `google-chrome`, `chromium`, `msedge`, `firefox`, `brave`, `opera` beenden.
  - **Standby:**
    - *Windows:* `SetSuspendState` aus `powrprof` (Crate `windows`).
    - *macOS:* `pmset sleepnow`.
    - *Linux:* `systemctl suspend`.

### Native-Messaging-Host `adt-host` (Rust)

- **Nachricht lesen:** von stdin, Format: 4-Byte-Längenpräfix in nativer Byte-Reihenfolge, dann UTF-8-JSON.
- **Weitergeben:** Jede Nachricht geht als JSON-Zeile per TCP an `127.0.0.1:9005`, mit 2 s Timeout. Läuft die App nicht, wird die Nachricht verworfen.
- **Ende:** Bei EOF auf stdin beenden. Niemals etwas auf stdout schreiben, außer gültigen Native-Messaging-Antworten.
- **Manifest:**
  - Name `com.antidoomscroll.timer`, `"type": "stdio"`, `path` = absoluter Pfad zu `adt-host`.
  - Chromium: `allowed_origins: ["chrome-extension://<ID>/"]`.
  - Firefox: eigenes Manifest mit `allowed_extensions: ["<gecko-id>"]`.
- **Ablageorte** (vor dem Umsetzen mit den offiziellen Docs von Chrome und Mozilla abgleichen):
  - **Windows:** Registry `HKCU\Software\Google\Chrome\NativeMessagingHosts\<name>` sowie die Einträge für Edge und Firefox (`HKCU\Software\Microsoft\Edge\…`, `HKCU\Software\Mozilla\NativeMessagingHosts\…`). Der Standardwert ist jeweils der Pfad zur Manifest-Datei.
  - **macOS:** `~/Library/Application Support/{Google/Chrome, Chromium, Microsoft Edge, BraveSoftware/Brave-Browser}/NativeMessagingHosts/` und `~/Library/Application Support/Mozilla/NativeMessagingHosts/`.
  - **Linux:** `~/.config/{google-chrome, chromium, microsoft-edge, BraveSoftware/Brave-Browser}/NativeMessagingHosts/` und `~/.mozilla/native-messaging-hosts/`.

### Browser-Erweiterung (TypeScript)

- **Builds:** Eine Codebasis mit Build nach `dist/chromium/` und `dist/firefox/`. Safari entsteht später aus dem Chromium-Build.
- **Manifest V3:** für Chromium mit `background.service_worker`, für Firefox mit `background.scripts` und `browser_specific_settings.gecko.id`.
- **Feste Chromium-ID:** über einen `key` im Manifest. Erzeuge das Schlüsselpaar einmal. Der öffentliche Schlüssel kommt ins Manifest, der private nicht ins Repo. Die abgeleitete ID wird in der Tauri-App als Konstante hinterlegt.
- **Erkennung:**
  - Ein **Content-Script** auf `youtube.com` und `instagram.com` prüft etwa alle 500 ms `location.href` und hört zusätzlich auf `popstate`. Neue URLs schickt es per `runtime.sendMessage` an den Hintergrund.
  - Zusätzlich, wo vorhanden, `webNavigation.onHistoryStateUpdated` und `tabs.onUpdated`.
- **Was zählt:** YouTube `/shorts/<id>` sowie Instagram `/reel/<id>` und `/reels/<id>`.
- **Normalisierung:** `origin + pathname`, ohne Query und ohne Slash am Ende. Doppelte Meldungen derselben URL hintereinander verwerfen.
- **Senden:** über `runtime.connectNative("com.antidoomscroll.timer")`. Die Verbindung wird erst beim Senden aufgebaut, weil der Service Worker jederzeit beendet werden kann. Bricht sie ab, wird sie neu aufgebaut.
- **Berechtigungen:** so wenige wie möglich (`nativeMessaging`, `webNavigation`, `tabs` nur wenn nötig, Host-Rechte nur für YouTube und Instagram).

### Safari (macOS, Phase 5)

1. **Umwandeln:** `xcrun safari-web-extension-converter` auf den Chromium-Build anwenden, daraus das Xcode-Projekt erzeugen.
2. **Senden:** In Safari verschickt die Erweiterung mit `browser.runtime.sendNativeMessage(...)`.
3. **Handler:** `SafariWebExtensionHandler` (Swift) leitet die Nachricht als JSON-Zeile per TCP an `127.0.0.1:9005` weiter. Das braucht das Entitlement `com.apple.security.network.client`.
4. **Einbetten:** Das gebaute `.appex` kommt per Post-Build-Skript nach `Contents/PlugIns/` im Tauri-`.app`. Danach wird alles mit derselben Team-ID signiert.
5. **Voraussetzung:** Weitergeben geht nur mit Apple-Developer-Account. Ohne Account bleibt es beim lokalen Test über „Nicht signierte Erweiterungen erlauben“.

## Build und Release

- **GitHub Actions** mit Matrix `windows-latest`, `macos-latest` und `ubuntu-22.04` über `tauri-apps/tauri-action`. Ergebnisse: `.msi` bzw. `.exe`, `.dmg` und `.AppImage` bzw. `.deb`. Dazu die Erweiterungen als ZIP für Chromium und Firefox.
- **Signierung:** Ohne Signatur warnt Windows (SmartScreen) und macOS (Gatekeeper). Beides ist vorerst in Ordnung, im README dokumentieren.
- **Aufräumen:** `build/`, `dist/`, `__pycache__/` und `main.exe` aus dem Repo entfernen und eine `.gitignore` anlegen.
- **README:** neu schreiben, mit Installation pro System und pro Browser.

## Phasen und Abnahme

Jede Phase endet mit einem Commit auf `tauri-rewrite` und einem kurzen Bericht, was getestet wurde.

1. **Kern und UI** (macOS lokal): Die Tauri-App läuft, Einstellungen werden gespeichert, der Timer läuft.
   **Abnahme:** Rust-Unit-Tests für die Timer-Logik, nämlich Gnadenvideo, Duplikate, `stopped` ohne Aktionen und `time`/`limit` mit Aktionen. Eine per `nc` an Port 9005 geschickte Zeile erhöht den Zähler.
2. **`adt-host` und Erweiterung** (Chrome und Firefox, macOS): Die Einrichtung schreibt die Manifeste.
   **Abnahme:** YouTube Shorts in Chrome und in Firefox öffnen und wischen, der Zähler in der App steigt um genau 1 pro Video.
3. **Aktionen auf allen Systemen:** Browser schließen und Standby.
   **Abnahme:** Auf macOS manuell getestet, für Windows und Linux in CI gebaut. Ungetestetes im Bericht klar benennen.
4. **CI und Release:** Der Workflow baut alle drei Systeme und die Erweiterungs-ZIPs.
5. **Safari:** wie oben beschrieben.
6. **Altcode entfernen:** Python-App, Bridge und `setup.py` löschen (sie bleiben in der Git-Historie), README aktualisieren.

## Offene Entscheidungen (Standard in Klammern; beim Nutzer nachfragen, falls unklar)

- Sollen normale YouTube-Videos (`/watch?v=`) mitzählen? (**Nein**, nur Shorts und Reels, wie im README versprochen. Die alte Erweiterung hat sie mitgezählt.)
- Sollen Browser auf dem Mac sanft beendet oder hart abgeschossen werden? (**Sanft**, hart nur als Rückfall.)
- Soll die App beim Login automatisch starten? (**Ja**, abschaltbar in den Einstellungen.)
- Soll ein Apple-Developer-Account für Signierung und Safari genutzt werden? (Beim Nutzer erfragen, bevor Phase 5 beginnt.)
