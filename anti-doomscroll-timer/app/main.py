"""Anti-Doomscroll & Timer – desktop app.

The window is an HTML/CSS/JavaScript page (app/web/) shown with pywebview.
This file holds everything that needs the operating system: the socket that
receives video URLs from the browser extension, the timer, the config file and
the actions run when a limit is reached (closing browsers, standby).
"""

import os
import sys
import re
import json
import math
import time
import socket
import threading
import subprocess

import webview

PORT = 9005
BROWSERS = ["chrome.exe", "msedge.exe", "firefox.exe", "opera.exe", "brave.exe"]
LANGUAGES = {"DE", "EN", "FR", "ZH", "RU"}
THEMES = {"light", "dark", "system"}

DEFAULT_CONFIG = {
    "language": "EN",
    "time_limit": "15",
    "video_limit": "5",
    "close_browser": True,
    "standby": False,
    "theme": "dark",
}


def app_dir():
    """Folder for config.json: next to the .exe when frozen, else next to this script."""
    if getattr(sys, "frozen", False):
        return os.path.dirname(sys.executable)
    return os.path.dirname(os.path.abspath(__file__))


def resource_dir():
    """Folder that holds the bundled web/ files (PyInstaller unpacks them to _MEIPASS)."""
    return getattr(sys, "_MEIPASS", os.path.dirname(os.path.abspath(__file__)))


# ---------------------------------------------------------------------------
# Socket server: receives {"url": ...} lines from bridge/host.py
# ---------------------------------------------------------------------------

class SocketServer:
    def __init__(self, port, on_url):
        self.port = port
        self.on_url = on_url
        self.running = False
        self.sock = None

    def start(self):
        self.running = True
        self.thread = threading.Thread(target=self._run, daemon=True)
        self.thread.start()

    def _run(self):
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        # Do NOT use SO_REUSEADDR — we want an error if another instance is already running
        self.sock.settimeout(1.0)
        try:
            self.sock.bind(("127.0.0.1", self.port))
            self.sock.listen(5)
            print(f"[Server] Listening on port {self.port}")
            while self.running:
                try:
                    conn, _ = self.sock.accept()
                except socket.timeout:
                    continue
                except Exception as e:
                    if not self.running:
                        break
                    print(f"[Server] Accept error: {e}")
                    continue
                try:
                    self._handle(conn)
                finally:
                    conn.close()
        except Exception as e:
            print(f"[Server] Bind error: {e}")
        finally:
            self.sock.close()
            print("[Server] Server stopped.")

    def _handle(self, conn):
        conn.settimeout(2.0)
        data = b""
        try:
            # Read until we get a newline or the connection closes
            while b"\n" not in data:
                chunk = conn.recv(1024)
                if not chunk:
                    break
                data += chunk
        except socket.timeout:
            pass
        for line in data.decode("utf-8", errors="replace").split("\n"):
            if not line.strip():
                continue
            try:
                msg = json.loads(line)
            except Exception as e:
                print(f"[Server] Error parsing JSON: {e}")
                continue
            if isinstance(msg, dict) and "url" in msg:
                self.on_url(str(msg["url"]))

    def stop(self):
        self.running = False


# ---------------------------------------------------------------------------
# Timer: single source of truth for countdown, video count and limits
# ---------------------------------------------------------------------------

def parse_minutes(text):
    nums = re.findall(r"\d+", str(text))
    minutes = int(nums[0]) if nums else 15  # Fallback default
    return max(1, minutes)


def parse_video_limit(text):
    # Match various language terms for off/disabled
    off_terms = ["aus", "kein", "off", "desactive", "关闭", "выкл"]
    text_lower = str(text).lower()
    if any(term in text_lower for term in off_terms):
        return 0  # No limit
    nums = re.findall(r"\d+", str(text))
    return int(nums[0]) if nums else 0


class Timer:
    def __init__(self):
        self._lock = threading.Lock()
        self.running = False
        self.deadline = 0.0       # time.monotonic() at which the time runs out
        self.time_left = 0        # seconds, frozen when the timer stops
        self.total_time = 0       # seconds
        self.video_count = 0
        self.video_limit = 0
        self.seen_urls = set()
        self.result = None        # None | "stopped" | "time" | "limit"
        self.close_browser = False
        self.standby = False
        self._run_id = 0

    def state(self):
        with self._lock:
            return self._state()

    def _state(self):
        time_left = self.time_left
        if self.running:
            time_left = max(0, math.ceil(self.deadline - time.monotonic()))
        return {
            "running": self.running,
            "time_left": time_left,
            "total_time": self.total_time,
            "video_count": self.video_count,
            "video_limit": self.video_limit,
            "result": self.result,
        }

    def start(self, time_limit, video_limit, close_browser, standby):
        with self._lock:
            if self.running:
                return self._state()
            minutes = parse_minutes(time_limit)
            self.total_time = minutes * 60
            self.time_left = self.total_time
            self.deadline = time.monotonic() + self.total_time
            self.video_limit = parse_video_limit(video_limit)
            self.video_count = 0
            self.seen_urls.clear()
            self.close_browser = bool(close_browser)
            self.standby = bool(standby)
            self.result = None
            self.running = True
            self._run_id += 1
            run_id = self._run_id
            print(f"[Timer] Started. Time: {minutes}m, Video Limit: {self.video_limit}")

        threading.Thread(target=self._watch_deadline, args=(run_id,), daemon=True).start()
        return self.state()

    def stop(self):
        with self._lock:
            if self.running:
                self._finish("stopped")
            return self._state()

    def handle_url(self, url):
        with self._lock:
            if not self.running:
                print(f"[App] Ignored URL (timer not running): {url}")
                return
            if url in self.seen_urls:
                return
            self.seen_urls.add(url)
            self.video_count += 1
            print(f"[App] New Video detected: {url}. Total: {self.video_count}")

            # The limit-th video may still be watched; scrolling to the next one ends it
            if self.video_limit > 0 and self.video_count > self.video_limit:
                print(f"[App] Video limit exceeded ({self.video_limit} allowed, got {self.video_count})!")
                self._finish("limit")

    def _watch_deadline(self, run_id):
        while True:
            time.sleep(0.2)
            with self._lock:
                if not self.running or self._run_id != run_id:
                    return
                if time.monotonic() >= self.deadline:
                    self._finish("time")
                    return

    def _finish(self, reason):
        """Stop the timer. Caller must hold the lock."""
        self.time_left = max(0, math.ceil(self.deadline - time.monotonic()))
        if reason == "time":
            self.time_left = 0
        self.running = False
        self.result = reason
        print(f"[Timer] Stopped: {reason}")
        if reason in ("time", "limit"):
            close_browser, standby = self.close_browser, self.standby
            # Run in the background so the window can show the red message first
            threading.Thread(
                target=execute_actions, args=(close_browser, standby), daemon=True
            ).start()


# ---------------------------------------------------------------------------
# System actions (Windows)
# ---------------------------------------------------------------------------

def execute_actions(close_browser, standby):
    time.sleep(0.5)
    if close_browser:
        print("[App] Closing browsers...")
        close_browsers()
    if standby:
        print("[App] Putting PC to standby...")
        put_to_standby()


def close_browsers():
    if sys.platform != "win32":
        print("[App] Closing browsers is only supported on Windows.")
        return
    for browser in BROWSERS:
        try:
            subprocess.run(
                ["taskkill", "/F", "/IM", browser],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                creationflags=subprocess.CREATE_NO_WINDOW,
            )
        except Exception as e:
            print(f"Failed to kill {browser}: {e}")


def put_to_standby():
    if sys.platform != "win32":
        print("[App] Standby is only supported on Windows.")
        return
    # PowerShell command for entering sleep mode
    cmd = (
        'powershell -Command "Add-Type -Assembly System.Windows.Forms; '
        "[System.Windows.Forms.Application]::SetSuspendState("
        '[System.Windows.Forms.PowerState]::Suspend, $false, $false)"'
    )
    try:
        subprocess.run(
            cmd,
            shell=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            creationflags=subprocess.CREATE_NO_WINDOW,
        )
    except Exception as e:
        print(f"Error putting to standby: {e}")


# ---------------------------------------------------------------------------
# Config file
# ---------------------------------------------------------------------------

class ConfigStore:
    def __init__(self, path):
        self.path = path
        self._lock = threading.Lock()

    def load(self):
        config = dict(DEFAULT_CONFIG)
        try:
            if os.path.exists(self.path):
                with open(self.path, "r", encoding="utf-8") as f:
                    config.update(self._clean(json.load(f)))
        except Exception as e:
            print(f"[Config] Error loading config: {e}")
        return config

    def save(self, data):
        config = self.load()
        config.update(self._clean(data))
        try:
            with self._lock, open(self.path, "w", encoding="utf-8") as f:
                json.dump(config, f, indent=4)
        except Exception as e:
            print(f"[Config] Error saving config: {e}")
        return config

    @staticmethod
    def _clean(data):
        """Keep only known keys with sensible values."""
        if not isinstance(data, dict):
            return {}
        clean = {}
        if data.get("language") in LANGUAGES:
            clean["language"] = data["language"]
        if data.get("theme") in THEMES:
            clean["theme"] = data["theme"]
        for key in ("time_limit", "video_limit"):
            if key in data and data[key] is not None:
                clean[key] = str(data[key])
        for key in ("close_browser", "standby"):
            if key in data:
                clean[key] = bool(data[key])
        return clean


# ---------------------------------------------------------------------------
# JavaScript API (window.pywebview.api in app/web/app.js)
# ---------------------------------------------------------------------------

class Api:
    # Attributes start with "_" so pywebview does not expose them to JavaScript.
    def __init__(self, timer, config_store):
        self._timer = timer
        self._config = config_store

    def get_config(self):
        return self._config.load()

    def save_config(self, data):
        return self._config.save(data)

    def get_state(self):
        return self._timer.state()

    def start(self, settings):
        config = self._config.save(settings or {})
        return self._timer.start(
            config["time_limit"],
            config["video_limit"],
            config["close_browser"],
            config["standby"],
        )

    def stop(self):
        return self._timer.stop()


# ---------------------------------------------------------------------------
# Startup
# ---------------------------------------------------------------------------

def is_port_in_use(port):
    """Check if a port is already in use by trying to connect to it."""
    try:
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
            s.settimeout(0.5)
            s.connect(("127.0.0.1", port))
            return True  # Connection succeeded — something is already listening
    except OSError:
        return False  # Port is free


def show_error(title, text):
    if sys.platform == "win32":
        import ctypes
        ctypes.windll.user32.MessageBoxW(None, text, title, 0x10)  # MB_ICONERROR
    else:
        print(f"{title}: {text}", file=sys.stderr)


def main():
    if is_port_in_use(PORT):
        show_error(
            "Anti-Doomscroll",
            f"Die App läuft bereits!\nPort {PORT} ist bereits belegt.\n\n"
            "Bitte schließe die andere Instanz zuerst.",
        )
        return

    timer = Timer()
    config_store = ConfigStore(os.path.join(app_dir(), "config.json"))
    server = SocketServer(PORT, timer.handle_url)
    server.start()

    dark = config_store.load().get("theme") != "light"
    webview.create_window(
        "Anti-Doomscroll & Timer",
        url=os.path.join(resource_dir(), "web", "index.html"),
        js_api=Api(timer, config_store),
        width=480,
        height=480,
        resizable=False,
        background_color="#242424" if dark else "#F2F2F4",
    )
    try:
        webview.start(debug="--debug" in sys.argv)
    finally:
        server.stop()


if __name__ == "__main__":
    main()
