import { test } from "node:test";
import assert from "node:assert/strict";
import { normalizeVideoUrl } from "../src/video-url.ts";

test("YouTube Shorts count, normalized to origin + path", () => {
  assert.equal(normalizeVideoUrl("https://www.youtube.com/shorts/abc_D-1?feature=share"), "https://www.youtube.com/shorts/abc_D-1");
  assert.equal(normalizeVideoUrl("https://m.youtube.com/shorts/xyz/"), "https://m.youtube.com/shorts/xyz");
  assert.equal(normalizeVideoUrl("https://youtube.com/shorts/xyz#t=3"), "https://youtube.com/shorts/xyz");
});

test("Instagram /reel/ and /reels/ count", () => {
  assert.equal(normalizeVideoUrl("https://www.instagram.com/reel/C1a2B3/"), "https://www.instagram.com/reel/C1a2B3");
  assert.equal(normalizeVideoUrl("https://www.instagram.com/reels/C1a2B3/?igsh=x"), "https://www.instagram.com/reels/C1a2B3");
});

test("everything else does not count", () => {
  for (const url of [
    "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
    "https://www.youtube.com/shorts/",
    "https://www.youtube.com/shorts",
    "https://www.youtube.com/",
    "https://www.youtube.com/shorts/a/b",
    "https://www.instagram.com/reels/",
    "https://www.instagram.com/p/C1a2B3/",
    "https://evil-youtube.com/shorts/abc",
    "https://youtube.com.evil.net/shorts/abc",
    "ftp://www.youtube.com/shorts/abc",
    "not a url",
  ]) {
    assert.equal(normalizeVideoUrl(url), null, url);
  }
});
