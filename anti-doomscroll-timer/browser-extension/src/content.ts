// Runs on youtube.com and instagram.com. Both are single-page apps, so the
// URL changes without a page load: check location.href every 500 ms and on
// popstate, and tell the background script about every new video URL.
import { api, type UrlMessage } from "./api.ts";
import { normalizeVideoUrl } from "./video-url.ts";

let lastHref = "";
let timer: ReturnType<typeof setInterval> | undefined;

function check() {
  const href = location.href;
  if (href === lastHref) return;
  lastHref = href;
  const url = normalizeVideoUrl(href);
  if (!url) return;
  const message: UrlMessage = { type: "video-url", url };
  try {
    // The promise rejects while the background script is starting; the
    // background also watches the tabs, so nothing is lost.
    Promise.resolve(api.runtime.sendMessage(message)).catch(() => {});
  } catch {
    // The extension was reloaded or removed: this old script has to stop.
    if (timer !== undefined) clearInterval(timer);
    removeEventListener("popstate", check);
  }
}

timer = setInterval(check, 500);
addEventListener("popstate", check);
check();
