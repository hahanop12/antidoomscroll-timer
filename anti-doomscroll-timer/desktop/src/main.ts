// UI of the Anti-Doomscroll Timer. The Rust core owns the timer, the video
// counter, the settings file and the system actions; this script shows its
// state (event "timer-state") and sends user input through commands.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { TRANSLATIONS, type Language, type TextKey } from "./i18n";

type Theme = "light" | "dark" | "system";
type EndReason = "stopped" | "time" | "limit";

interface Config {
  language: Language;
  theme: Theme;
  time_limit: number;
  video_limit: number;
  close_browser: boolean;
  standby: boolean;
  autostart: boolean;
}

interface TimerState {
  running: boolean;
  time_left: number;
  total_time: number;
  video_count: number;
  video_limit: number;
  result: EndReason | null;
}

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

const els = {
  langBtn: $<HTMLButtonElement>("lang-btn"),
  langMenu: $<HTMLDivElement>("lang-menu"),
  settingsBtn: $<HTMLButtonElement>("settings-btn"),
  dashboard: $("dashboard"),
  settings: $("settings"),
  countdown: $("countdown"),
  progressBar: $("progress-bar"),
  info: $("info"),
  toggleBtn: $<HTMLButtonElement>("toggle-btn"),
  form: $<HTMLFormElement>("settings-form"),
  timeLimit: $<HTMLInputElement>("time-limit"),
  videoLimit: $<HTMLInputElement>("video-limit"),
  theme: $<HTMLSelectElement>("theme"),
  closeBrowser: $<HTMLInputElement>("close-browser"),
  standby: $<HTMLInputElement>("standby"),
  autostart: $<HTMLInputElement>("autostart"),
};

let config: Config = {
  language: "EN",
  theme: "dark",
  time_limit: 15,
  video_limit: 5,
  close_browser: true,
  standby: false,
  autostart: true,
};

let state: TimerState = {
  running: false,
  time_left: 0,
  total_time: 0,
  video_count: 0,
  video_limit: 0,
  result: null,
};

let busy = false;

// ---------- Helpers ----------

const t = (key: TextKey): string => (TRANSLATIONS[config.language] ?? TRANSLATIONS.EN)[key];

function formatTime(totalSeconds: number): string {
  const s = Math.max(0, totalSeconds);
  const parts = [Math.floor(s / 3600), Math.floor((s % 3600) / 60), s % 60];
  return parts.map((n) => String(n).padStart(2, "0")).join(":");
}

type Tone = "running" | "warning" | "danger" | null;

function setTone(el: HTMLElement, tone: Tone) {
  el.classList.remove("is-running", "is-warning", "is-danger");
  if (tone) el.classList.add(`is-${tone}`);
}

// ---------- Language & theme ----------

function applyLanguage() {
  document.documentElement.lang = config.language.toLowerCase();
  document.title = t("title");
  document.querySelectorAll<HTMLElement>("[data-i18n]").forEach((el) => {
    el.textContent = t(el.dataset.i18n as TextKey);
  });
  document.querySelectorAll<HTMLInputElement>("[data-i18n-placeholder]").forEach((el) => {
    el.placeholder = t(el.dataset.i18nPlaceholder as TextKey);
  });
  document.querySelectorAll<HTMLElement>("[data-i18n-title]").forEach((el) => {
    el.title = t(el.dataset.i18nTitle as TextKey);
  });
  els.langBtn.textContent = config.language;
  els.langMenu.querySelectorAll<HTMLElement>("[data-lang]").forEach((b) => {
    b.setAttribute("aria-current", String(b.dataset.lang === config.language));
  });
  render();
}

function applyTheme() {
  document.documentElement.dataset.theme = config.theme;
  els.theme.value = config.theme;
}

function openLangMenu() {
  if (state.running) return;
  els.langMenu.hidden = false;
  els.langBtn.setAttribute("aria-expanded", "true");
  const current = els.langMenu.querySelector<HTMLElement>('[aria-current="true"]');
  (current ?? els.langMenu.querySelector<HTMLElement>("button"))?.focus();
}

function closeLangMenu() {
  els.langMenu.hidden = true;
  els.langBtn.setAttribute("aria-expanded", "false");
}

// ---------- Views ----------

function showDashboard() {
  els.settings.hidden = true;
  els.dashboard.hidden = false;
  els.settingsBtn.hidden = false;
}

function showSettings() {
  if (state.running) return;
  closeLangMenu();
  els.timeLimit.value = String(config.time_limit);
  els.videoLimit.value = String(config.video_limit);
  els.closeBrowser.checked = config.close_browser;
  els.standby.checked = config.standby;
  els.autostart.checked = config.autostart;
  els.theme.value = config.theme;
  els.dashboard.hidden = true;
  els.settings.hidden = false;
  els.settingsBtn.hidden = true;
  els.timeLimit.focus();
}

function readSettingsForm() {
  const time = parseInt(els.timeLimit.value, 10);
  const videos = parseInt(els.videoLimit.value, 10);
  config.time_limit = Number.isFinite(time) && time > 0 ? Math.min(time, 1440) : 15;
  config.video_limit = Number.isFinite(videos) && videos >= 0 ? Math.min(videos, 999) : 0;
  config.close_browser = els.closeBrowser.checked;
  config.standby = els.standby.checked;
  config.autostart = els.autostart.checked;
  config.theme = els.theme.value as Theme;
}

async function saveConfig() {
  try {
    config = await invoke<Config>("save_config", { config });
  } catch (e) {
    console.error("save_config failed", e);
  }
}

// ---------- Rendering ----------

function render() {
  const s = state;
  els.langBtn.disabled = s.running;
  els.settingsBtn.disabled = s.running;
  if (s.running) {
    closeLangMenu();
    if (!els.settings.hidden) showDashboard();
  }

  els.toggleBtn.textContent = t(s.running ? "btn_stop_timer" : "btn_start_timer");
  els.toggleBtn.classList.toggle("btn-start", !s.running);
  els.toggleBtn.classList.toggle("btn-stop", s.running);
  els.toggleBtn.disabled = busy;

  const finished = !s.running && (s.result === "time" || s.result === "limit");
  const active = s.running || finished;
  if (active) {
    els.countdown.textContent = formatTime(s.time_left);
    const ratio = s.total_time > 0 ? s.time_left / s.total_time : 0;
    els.progressBar.style.width = `${Math.max(0, Math.min(1, ratio)) * 100}%`;
  } else {
    els.countdown.textContent = formatTime(0);
    els.progressBar.style.width = "100%";
  }

  const limit = active ? s.video_limit : config.video_limit;
  const stats = t("stats_videos")
    .replace("{count}", String(active ? s.video_count : 0))
    .replace("{limit}", limit > 0 ? String(limit) : t("unlimited"));

  let tone: Tone = null;
  let text = stats;
  if (finished) {
    tone = "danger";
    text = t(s.result === "limit" ? "limit_reached" : "time_expired");
  } else if (!s.running && s.result === "stopped") {
    text = t("timer_stopped");
  } else if (s.running && limit > 0 && s.video_count === limit) {
    tone = "warning";
    text = stats + t("stats_last_video");
  } else if (s.running && limit > 0 && s.video_count > limit) {
    tone = "danger";
    text = stats + t("stats_limit_exceeded");
  }

  els.info.textContent = text;
  setTone(els.info, tone);
  setTone(els.countdown, tone ?? (s.running ? "running" : null));
}

// ---------- Events ----------

els.langBtn.addEventListener("click", (e) => {
  e.stopPropagation();
  if (els.langMenu.hidden) openLangMenu();
  else closeLangMenu();
});

els.langMenu.addEventListener("click", async (e) => {
  const btn = (e.target as HTMLElement).closest<HTMLElement>("[data-lang]");
  if (!btn) return;
  config.language = btn.dataset.lang as Language;
  closeLangMenu();
  els.langBtn.focus();
  applyLanguage();
  await saveConfig();
});

els.langMenu.addEventListener("keydown", (e) => {
  const items = [...els.langMenu.querySelectorAll<HTMLElement>("button")];
  const i = items.indexOf(document.activeElement as HTMLElement);
  if (e.key === "ArrowDown") {
    e.preventDefault();
    items[(i + 1) % items.length].focus();
  }
  if (e.key === "ArrowUp") {
    e.preventDefault();
    items[(i - 1 + items.length) % items.length].focus();
  }
});

document.addEventListener("click", (e) => {
  if (!els.langMenu.hidden && !els.langMenu.contains(e.target as Node)) closeLangMenu();
});

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && !els.langMenu.hidden) {
    closeLangMenu();
    els.langBtn.focus();
  }
});

els.settingsBtn.addEventListener("click", showSettings);

els.theme.addEventListener("change", async () => {
  config.theme = els.theme.value as Theme;
  applyTheme();
  await saveConfig();
});

els.form.addEventListener("submit", async (e) => {
  e.preventDefault();
  readSettingsForm();
  applyTheme();
  showDashboard();
  render();
  await saveConfig();
});

els.toggleBtn.addEventListener("click", async () => {
  if (busy) return;
  busy = true;
  render();
  try {
    state = state.running
      ? await invoke<TimerState>("stop")
      : await invoke<TimerState>("start", { settings: config });
  } catch (e) {
    console.error("start/stop failed", e);
  } finally {
    busy = false;
    render();
  }
});

// ---------- Startup ----------

async function init() {
  applyTheme();
  applyLanguage();
  await listen<TimerState>("timer-state", (event) => {
    state = event.payload;
    render();
  });
  try {
    config = await invoke<Config>("get_config");
    state = await invoke<TimerState>("get_state");
  } catch (e) {
    console.error("loading failed", e);
  }
  applyTheme();
  applyLanguage();
}

init();
