// Firefox and Safari offer the promise-based `browser` namespace, Chromium
// offers `chrome`. Both have the calls used here.
export const api: typeof chrome =
  (globalThis as unknown as { browser?: typeof chrome }).browser ?? chrome;

export const NATIVE_HOST = "com.antidoomscroll.timer";

export interface UrlMessage {
  type: "video-url";
  url: string;
}
