# Testing

## Automated

```bash
cd anti-doomscroll-timer/desktop && npm run test        # builds adt-host, then cargo test for app + host
cd anti-doomscroll-timer/browser-extension && npm test  # URL matching, extension IDs match the app
node anti-doomscroll-timer/safari/build.mjs --test      # macOS: Safari handler's message check and TCP forwarding
```

The Rust tests cover the timer (grace video, duplicates, `stopped` without
actions, `time`/`limit` with actions), the settings file, the TCP line
parser, the native-messaging framing of `adt-host`, the host manifests and
the order of the actions (close browsers, then standby).

## Port 9005 by hand

A debug build starts a run right away when `ADT_DEV_START` is set, so no
click is needed:

```bash
cd anti-doomscroll-timer
cargo build -p anti-doomscroll-timer
ADT_DEV_START=1 ./target/debug/anti-doomscroll-timer
# second terminal:
printf '{"url":"https://www.youtube.com/shorts/a"}\n' | nc -w 1 127.0.0.1 9005
```

The app logs `[server] Counted` and `[timer] videos 1/…` to stderr.
Set `"close_browser": false` in the config file first if your browsers should
stay open when the limit is reached:
`~/Library/Application Support/com.antidoomscroll.timer/config.json` (macOS),
`%APPDATA%\com.antidoomscroll.timer\config.json` (Windows),
`~/.config/com.antidoomscroll.timer/config.json` (Linux).

## Safari by hand

```bash
cd anti-doomscroll-timer/desktop && npm run tauri build -- --bundles app
pluginkit -m -i com.antidoomscroll.timer.safari-extension   # listed after the app was opened once
```

Then follow the Safari steps in the main README (allow unsigned extensions,
turn the extension on, allow it on YouTube and Instagram), start a timer and
swipe through Shorts. The handler logs to the system log under the subsystem
`com.antidoomscroll.timer.safari-extension` when the app cannot be reached.

## Status

| What | macOS | Windows | Linux |
|---|---|---|---|
| Timer, settings, UI | tested | built in CI | built in CI |
| Line via `nc` raises the count | tested | – | – |
| `adt-host` → app | tested (framed stdin) | built in CI | built in CI |
| Extension, Chromium | tested in Brave (fresh profile, 4 swipes = +4, swiping back = +0) | not tested | not tested |
| Extension, Firefox | not tested (not installed on the test Mac) | not tested | not tested |
| Extension, Safari | tested in Safari 27.2 with "Allow unsigned extensions": URLs arrive through the .appex handler, one count per Short (1/3, 2/3, 3/3), the 4th ends the run with `limit` | – | – |
| Close browsers | tested (Brave quit gently after ~1 s; Safari quit gently at the end of the Safari test) | not tested | not tested |
| Standby | not tested (would put the test machine to sleep) | not tested | not tested |
| Host manifests written | tested (Chrome, Brave) | registry code checked with `cargo check` | not tested |
