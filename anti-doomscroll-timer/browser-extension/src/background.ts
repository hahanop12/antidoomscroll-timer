// Collects video URLs from the content script and from tab updates, drops
// repeats and sends each new one to the desktop app through the native host.
import { api, NATIVE_HOST, type UrlMessage } from "./api.ts";
import { normalizeVideoUrl } from "./video-url.ts";

// In Safari the message goes to the app's extension handler instead of a
// native-messaging host started by the browser.
const isSafari = api.runtime.getURL("").startsWith("safari-web-extension:");

let port: chrome.runtime.Port | null = null;
let lastSent = "";

function connect(): chrome.runtime.Port {
  const p = api.runtime.connectNative(NATIVE_HOST);
  p.onDisconnect.addListener(() => {
    // Reading lastError keeps Chrome from logging it as unchecked.
    const error = api.runtime.lastError;
    if (error) console.warn("native host disconnected:", error.message);
    if (port === p) port = null;
  });
  return p;
}

function send(url: string) {
  if (isSafari) {
    Promise.resolve(api.runtime.sendNativeMessage(NATIVE_HOST, { url })).catch((e) =>
      console.warn("sendNativeMessage failed:", e),
    );
    return;
  }
  // The connection is made only when needed: the service worker can be
  // stopped at any time. A broken port is replaced once.
  for (let attempt = 0; attempt < 2; attempt++) {
    try {
      port ??= connect();
      port.postMessage({ url });
      return;
    } catch (e) {
      console.warn("posting to native host failed:", e);
      port = null;
    }
  }
}

function report(raw: string | undefined) {
  if (!raw) return;
  const url = normalizeVideoUrl(raw);
  if (!url || url === lastSent) return;
  lastSent = url;
  send(url);
}

api.runtime.onMessage.addListener((message: Partial<UrlMessage>, sender) => {
  if (sender.id === api.runtime.id && message?.type === "video-url" && typeof message.url === "string") {
    report(message.url);
  }
});

// Needs no "tabs" permission: changeInfo.url is given for the sites in host_permissions.
api.tabs.onUpdated.addListener((_tabId, changeInfo) => report(changeInfo.url));

// Only present when the "webNavigation" permission is granted (not requested by default).
api.webNavigation?.onHistoryStateUpdated.addListener((details) => report(details.url));
