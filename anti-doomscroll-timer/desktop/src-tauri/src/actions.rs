//! What happens when a run ends with `time` or `limit`: close the browsers,
//! then put the computer to sleep, each if enabled.

use std::time::Duration;

use crate::timer::Actions;

/// Delay before the actions, so the UI can show the red end message first.
pub const DELAY: Duration = Duration::from_millis(500);

pub trait ActionRunner {
    fn close_browsers(&self);
    fn standby(&self);
}

/// Runs the enabled actions in order: first close the browsers, then standby.
pub fn run(actions: Actions, runner: &dyn ActionRunner) {
    if actions.close_browser {
        runner.close_browsers();
    }
    if actions.standby {
        runner.standby();
    }
}

/// The real actions of this operating system.
pub struct SystemActions;

impl ActionRunner for SystemActions {
    fn close_browsers(&self) {
        eprintln!("[actions] closing browsers");
        platform::close_browsers();
    }

    fn standby(&self) {
        eprintln!("[actions] going to standby");
        platform::standby();
    }
}

/// Process helpers shared by all systems.
#[allow(dead_code)]
mod processes {
    use std::ffi::OsStr;
    use std::thread;
    use std::time::{Duration, Instant};

    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

    fn snapshot() -> System {
        let mut sys = System::new();
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        sys
    }

    fn name_matches(name: &OsStr, names: &[&str]) -> bool {
        let name = name.to_string_lossy();
        names.iter().any(|n| name.eq_ignore_ascii_case(n))
    }

    /// Process IDs whose name is one of `names` (case-insensitive).
    pub fn find(names: &[&str]) -> Vec<Pid> {
        let sys = snapshot();
        sys.processes()
            .iter()
            .filter(|(_, p)| name_matches(p.name(), names))
            .map(|(pid, _)| *pid)
            .collect()
    }

    /// Names from `names` that have a running process.
    pub fn running<'a>(names: &[&'a str]) -> Vec<&'a str> {
        let sys = snapshot();
        names
            .iter()
            .copied()
            .filter(|n| sys.processes().values().any(|p| name_matches(p.name(), &[n])))
            .collect()
    }

    /// Waits up to `grace` for all processes named `names` to end.
    pub fn wait_gone(names: &[&str], grace: Duration) -> bool {
        let until = Instant::now() + grace;
        loop {
            if find(names).is_empty() {
                return true;
            }
            if Instant::now() >= until {
                return false;
            }
            thread::sleep(Duration::from_millis(250));
        }
    }

    /// Kills the processes named `names` at once.
    pub fn kill(names: &[&str]) {
        let sys = snapshot();
        for p in sys.processes().values() {
            if name_matches(p.name(), names) && !p.kill() {
                eprintln!("[actions] could not kill {:?} ({})", p.name(), p.pid());
            }
        }
    }

    /// Asks the processes to end (SIGTERM), then kills what is left after `grace`.
    #[cfg(unix)]
    pub fn terminate_then_kill(names: &[&str], grace: Duration) {
        use sysinfo::Signal;
        let sys = snapshot();
        for p in sys.processes().values() {
            if name_matches(p.name(), names) {
                p.kill_with(Signal::Term);
            }
        }
        if !wait_gone(names, grace) {
            kill(names);
        }
    }
}

#[cfg(target_os = "windows")]
mod platform {
    const BROWSERS: [&str; 5] = ["chrome.exe", "msedge.exe", "firefox.exe", "opera.exe", "brave.exe"];

    pub fn close_browsers() {
        super::processes::kill(&BROWSERS);
    }

    pub fn standby() {
        use windows::Win32::System::Power::SetSuspendState;
        // Sleep (not hibernate), not forced, wake events allowed.
        let ok = unsafe { SetSuspendState(false, false, false) };
        if !ok {
            eprintln!("[actions] SetSuspendState failed");
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::process::{Command, Stdio};
    use std::time::Duration;

    use super::processes;

    /// (name for AppleScript, name of the main process)
    const BROWSERS: [(&str, &str); 7] = [
        ("Safari", "Safari"),
        ("Google Chrome", "Google Chrome"),
        ("Microsoft Edge", "Microsoft Edge"),
        ("Firefox", "firefox"),
        ("Brave Browser", "Brave Browser"),
        ("Opera", "Opera"),
        ("Arc", "Arc"),
    ];
    const GRACE: Duration = Duration::from_secs(5);

    pub fn close_browsers() {
        let process_names: Vec<&str> = BROWSERS.iter().map(|(_, p)| *p).collect();
        let running = processes::running(&process_names);
        if running.is_empty() {
            return;
        }
        // Quit gently first. Only running apps are asked: telling an app that is
        // not installed would make macOS ask where it is. The first time macOS
        // asks the user to allow automation of each browser.
        for (app, process) in BROWSERS {
            if running.contains(&process) {
                let script = format!("tell application \"{app}\" to quit");
                if let Err(e) = Command::new("/usr/bin/osascript")
                    .args(["-e", &script])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                {
                    eprintln!("[actions] osascript for {app} failed: {e}");
                }
            }
        }
        // Whatever is still running after the grace period is killed.
        if !processes::wait_gone(&running, GRACE) {
            eprintln!("[actions] browsers did not quit, killing them");
            processes::kill(&running);
        }
    }

    pub fn standby() {
        if let Err(e) = Command::new("/usr/bin/pmset").arg("sleepnow").status() {
            eprintln!("[actions] pmset sleepnow failed: {e}");
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use std::process::Command;
    use std::time::Duration;

    const BROWSERS: [&str; 10] = [
        "chrome",
        "google-chrome",
        "chromium",
        "chromium-browser",
        "msedge",
        "firefox",
        "firefox-bin",
        "brave",
        "opera",
        "vivaldi-bin",
    ];

    pub fn close_browsers() {
        // SIGTERM lets the browsers save their session; SIGKILL after 3 s.
        super::processes::terminate_then_kill(&BROWSERS, Duration::from_secs(3));
    }

    pub fn standby() {
        if let Err(e) = Command::new("systemctl").arg("suspend").status() {
            eprintln!("[actions] systemctl suspend failed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Recorder(RefCell<Vec<&'static str>>);

    impl ActionRunner for Recorder {
        fn close_browsers(&self) {
            self.0.borrow_mut().push("close");
        }
        fn standby(&self) {
            self.0.borrow_mut().push("standby");
        }
    }

    fn ran(close_browser: bool, standby: bool) -> Vec<&'static str> {
        let rec = Recorder::default();
        run(
            Actions {
                close_browser,
                standby,
            },
            &rec,
        );
        rec.0.into_inner()
    }

    #[test]
    fn close_comes_before_standby() {
        assert_eq!(ran(true, true), ["close", "standby"]);
        assert_eq!(ran(true, false), ["close"]);
        assert_eq!(ran(false, true), ["standby"]);
        assert!(ran(false, false).is_empty());
    }
}
