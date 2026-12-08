// UI logic for the Anti-Doomscroll timer.
// Python (app/main.py) owns the timer, the video counter and the system
// actions; this script only shows its state and sends user input to it
// through pywebview's bridge (window.pywebview.api).

const $ = (id) => document.getElementById(id);

const els = {
    langBtn: $("lang-btn"),
    langMenu: $("lang-menu"),
    settingsBtn: $("settings-btn"),
    dashboard: $("dashboard"),
    settings: $("settings"),
    countdown: $("countdown"),
    progressBar: $("progress-bar"),
    info: $("info"),
    toggleBtn: $("toggle-btn"),
    form: $("settings-form"),
    timeLimit: $("time-limit"),
    videoLimit: $("video-limit"),
    theme: $("theme"),
    closeBrowser: $("close-browser"),
    standby: $("standby"),
};

let api = null;
let config = {
    language: "EN",
    time_limit: "15",
    video_limit: "5",
    close_browser: true,
    standby: false,
    theme: "dark",
};
let state = {
    running: false,
    time_left: 0,
    total_time: 0,
    video_count: 0,
    video_limit: 0,
    result: null, // null | "stopped" | "time" | "limit"
};
let busy = false;

// ---------- Helpers ----------

const t = (key) => (TRANSLATIONS[config.language] || TRANSLATIONS.EN)[key];

function formatTime(totalSeconds) {
    const s = Math.max(0, totalSeconds);
    const h = Math.floor(s / 3600);
    const m = Math.floor((s % 3600) / 60);
    const sec = s % 60;
    return [h, m, sec].map((n) => String(n).padStart(2, "0")).join(":");
}

function configuredVideoLimit() {
    const n = parseInt(config.video_limit, 10);
    return Number.isFinite(n) && n > 0 ? n : 0;
}

function setTone(el, tone) {
    el.classList.remove("is-running", "is-warning", "is-danger");
    if (tone) el.classList.add(`is-${tone}`);
}

// ---------- Language & theme ----------

function applyLanguage() {
    document.documentElement.lang = config.language.toLowerCase();
    document.title = t("title");
    document.querySelectorAll("[data-i18n]").forEach((el) => {
        el.textContent = t(el.dataset.i18n);
    });
    document.querySelectorAll("[data-i18n-placeholder]").forEach((el) => {
        el.placeholder = t(el.dataset.i18nPlaceholder);
    });
    document.querySelectorAll("[data-i18n-title]").forEach((el) => {
        el.title = t(el.dataset.i18nTitle);
    });
    els.langBtn.textContent = config.language;
    els.langMenu.querySelectorAll("[data-lang]").forEach((b) => {
        b.setAttribute("aria-current", String(b.dataset.lang === config.language));
    });
    render();
}

function applyTheme() {
    const theme = ["light", "dark", "system"].includes(config.theme) ? config.theme : "dark";
    document.documentElement.dataset.theme = theme;
    els.theme.value = theme;
}

function openLangMenu() {
    if (state.running) return;
    els.langMenu.hidden = false;
    els.langBtn.setAttribute("aria-expanded", "true");
    const current = els.langMenu.querySelector('[aria-current="true"]');
    (current || els.langMenu.querySelector("button")).focus();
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
    els.timeLimit.value = config.time_limit;
    els.videoLimit.value = config.video_limit;
    els.closeBrowser.checked = !!config.close_browser;
    els.standby.checked = !!config.standby;
    els.theme.value = config.theme;
    els.dashboard.hidden = true;
    els.settings.hidden = false;
    els.settingsBtn.hidden = true;
    els.timeLimit.focus();
}

function readSettingsForm() {
    const time = parseInt(els.timeLimit.value, 10);
    const videos = parseInt(els.videoLimit.value, 10);
    config.time_limit = String(Number.isFinite(time) && time > 0 ? time : 15);
    config.video_limit = String(Number.isFinite(videos) && videos >= 0 ? videos : 0);
    config.close_browser = els.closeBrowser.checked;
    config.standby = els.standby.checked;
    config.theme = els.theme.value;
}

async function saveConfig() {
    if (api) await api.save_config(config);
}

// ---------- Rendering ----------

function render() {
    const s = state;
    const lockControls = s.running;

    els.langBtn.disabled = lockControls;
    els.settingsBtn.disabled = lockControls;
    if (lockControls) closeLangMenu();

    // Start / stop button
    els.toggleBtn.textContent = t(s.running ? "btn_stop_timer" : "btn_start_timer");
    els.toggleBtn.classList.toggle("btn-start", !s.running);
    els.toggleBtn.classList.toggle("btn-stop", s.running);
    els.toggleBtn.disabled = busy;

    // Countdown & progress
    const finished = !s.running && (s.result === "time" || s.result === "limit");
    if (s.running || finished) {
        els.countdown.textContent = formatTime(s.time_left);
        const ratio = s.total_time > 0 ? s.time_left / s.total_time : 0;
        els.progressBar.style.width = `${Math.max(0, Math.min(1, ratio)) * 100}%`;
    } else {
        els.countdown.textContent = formatTime(0);
        els.progressBar.style.width = "100%";
    }

    // Info line & colours
    const limit = s.running || finished ? s.video_limit : configuredVideoLimit();
    const stats = t("stats_videos")
        .replace("{count}", s.running || finished ? s.video_count : 0)
        .replace("{limit}", limit > 0 ? limit : t("unlimited"));

    let tone = null;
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
    setTone(els.countdown, tone || (s.running ? "running" : null));
}

async function refresh() {
    if (!api) return;
    try {
        const next = await api.get_state();
        if (next) {
            state = next;
            render();
        }
    } catch (e) {
        console.error("get_state failed", e);
    }
}

// ---------- Events ----------

els.langBtn.addEventListener("click", (e) => {
    e.stopPropagation();
    els.langMenu.hidden ? openLangMenu() : closeLangMenu();
});

els.langMenu.addEventListener("click", async (e) => {
    const btn = e.target.closest("[data-lang]");
    if (!btn) return;
    config.language = btn.dataset.lang;
    closeLangMenu();
    els.langBtn.focus();
    applyLanguage();
    await saveConfig();
});

els.langMenu.addEventListener("keydown", (e) => {
    const items = [...els.langMenu.querySelectorAll("button")];
    const i = items.indexOf(document.activeElement);
    if (e.key === "ArrowDown") { e.preventDefault(); items[(i + 1) % items.length].focus(); }
    if (e.key === "ArrowUp") { e.preventDefault(); items[(i - 1 + items.length) % items.length].focus(); }
});

document.addEventListener("click", (e) => {
    if (!els.langMenu.hidden && !els.langMenu.contains(e.target)) closeLangMenu();
});

document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && !els.langMenu.hidden) {
        closeLangMenu();
        els.langBtn.focus();
    }
});

els.settingsBtn.addEventListener("click", showSettings);

els.theme.addEventListener("change", async () => {
    config.theme = els.theme.value;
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
    if (!api || busy) return;
    busy = true;
    render();
    try {
        state = state.running ? await api.stop() : await api.start(config);
    } catch (e) {
        console.error("start/stop failed", e);
    } finally {
        busy = false;
        render();
    }
});

// ---------- Startup ----------

async function init() {
    api = window.pywebview.api;
    try {
        const saved = await api.get_config();
        if (saved) config = { ...config, ...saved };
    } catch (e) {
        console.error("get_config failed", e);
    }
    if (!TRANSLATIONS[config.language]) config.language = "EN";
    applyTheme();
    applyLanguage();
    await refresh();
    setInterval(refresh, 250);
}

applyTheme();
applyLanguage();

if (window.pywebview && window.pywebview.api) {
    init();
} else {
    window.addEventListener("pywebviewready", init, { once: true });
}
