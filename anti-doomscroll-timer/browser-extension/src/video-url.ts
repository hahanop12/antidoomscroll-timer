// Which URLs count as a video, and how they are normalized.
// Counted: YouTube /shorts/<id>, Instagram /reel/<id> and /reels/<id>.
// Normal YouTube videos (/watch?v=) do not count.

const SHORT = /^\/shorts\/[A-Za-z0-9_-]+$/;
const REEL = /^\/reels?\/[A-Za-z0-9_-]+$/;

const onSite = (host: string, site: string) => host === site || host.endsWith(`.${site}`);

/**
 * Returns `origin + pathname` (no query, no trailing slash) if `raw` is a
 * Short or a Reel, otherwise `null`.
 */
export function normalizeVideoUrl(raw: string): string | null {
  let url: URL;
  try {
    url = new URL(raw);
  } catch {
    return null;
  }
  if (url.protocol !== "https:" && url.protocol !== "http:") return null;
  const host = url.hostname.toLowerCase();
  const path = url.pathname.replace(/\/+$/, "");
  if (onSite(host, "youtube.com") && SHORT.test(path)) return url.origin + path;
  if (onSite(host, "instagram.com") && REEL.test(path)) return url.origin + path;
  return null;
}
