//! Registers `adt-host` as native-messaging host with the browsers. Runs at
//! every start and only writes what is missing or points to a wrong path.
//!
//! Locations (checked against the Chrome, Edge and MDN docs):
//! - Windows: a registry key under HKCU whose default value is the path of the
//!   manifest file; the manifest files live in the app data folder.
//! - macOS: `~/Library/Application Support/<browser>/NativeMessagingHosts/`,
//!   Firefox: `~/Library/Application Support/Mozilla/NativeMessagingHosts/`.
//! - Linux: `~/.config/<browser>/NativeMessagingHosts/`,
//!   Firefox: `~/.mozilla/native-messaging-hosts/`.
//!
//! On macOS and Linux a browser's folder is only written to when the browser
//! has been used once (its own folder exists), so no empty folders are created
//! for browsers that are not installed.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::json;

pub const HOST_NAME: &str = "com.antidoomscroll.timer";
/// Derived from the public `key` in browser-extension/src/manifest.base.json.
/// `npm test` in browser-extension checks that both still match.
pub const CHROMIUM_EXTENSION_ID: &str = "cmolabkbegnfbomhhbalopppbicghidb";
/// `browser_specific_settings.gecko.id` of the Firefox build.
pub const FIREFOX_EXTENSION_ID: &str = "anti-doomscroll-timer@antidoomscroll";

#[cfg(windows)]
pub const HOST_BINARY: &str = "adt-host.exe";
#[cfg(not(windows))]
pub const HOST_BINARY: &str = "adt-host";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flavor {
    Chromium,
    Firefox,
}

/// The manifest JSON for one browser family.
pub fn manifest(flavor: Flavor, host: &Path) -> String {
    let mut value = json!({
        "name": HOST_NAME,
        "description": "Anti-Doomscroll Timer native messaging host",
        "path": host.to_string_lossy(),
        "type": "stdio",
    });
    match flavor {
        Flavor::Chromium => {
            value["allowed_origins"] = json!([format!("chrome-extension://{CHROMIUM_EXTENSION_ID}/")])
        }
        Flavor::Firefox => value["allowed_extensions"] = json!([FIREFOX_EXTENSION_ID]),
    }
    let mut text = serde_json::to_string_pretty(&value).expect("manifest is valid JSON");
    text.push('\n');
    text
}

/// Writes `content` unless the file already holds exactly that. Returns
/// whether it wrote.
pub fn write_if_changed(path: &Path, content: &str) -> io::Result<bool> {
    if fs::read_to_string(path).is_ok_and(|old| old == content) {
        return Ok(false);
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, content)?;
    Ok(true)
}

/// Path of `adt-host` as the browsers should start it.
///
/// It is bundled next to the app binary. An AppImage is mounted at a new path
/// on every start, so there it is copied to `data_dir` first.
pub fn host_binary(data_dir: &Path) -> io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let bundled = exe
        .parent()
        .ok_or_else(|| io::Error::other("app binary has no folder"))?
        .join(HOST_BINARY);
    if !bundled.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} not found", bundled.display()),
        ));
    }
    if std::env::var_os("APPIMAGE").is_none() {
        return Ok(bundled);
    }
    let copy = data_dir.join(HOST_BINARY);
    let same = fs::read(&copy).ok() == Some(fs::read(&bundled)?);
    if !same {
        fs::create_dir_all(data_dir)?;
        fs::copy(&bundled, &copy)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&copy, fs::Permissions::from_mode(0o755))?;
        }
    }
    Ok(copy)
}

/// A folder the manifest goes into, written only if `requires` exists.
#[derive(Debug)]
pub struct Target {
    pub requires: PathBuf,
    pub dir: PathBuf,
    pub flavor: Flavor,
}

/// The manifest folders of this system (macOS and Linux).
#[cfg(target_os = "macos")]
pub fn targets(home: &Path) -> Vec<Target> {
    let support = home.join("Library/Application Support");
    let mut out: Vec<Target> = [
        "Google/Chrome",
        "Chromium",
        "Microsoft Edge",
        "BraveSoftware/Brave-Browser",
    ]
    .iter()
    .map(|b| Target {
        requires: support.join(b),
        dir: support.join(b).join("NativeMessagingHosts"),
        flavor: Flavor::Chromium,
    })
    .collect();
    out.push(Target {
        requires: support.join("Firefox"),
        dir: support.join("Mozilla/NativeMessagingHosts"),
        flavor: Flavor::Firefox,
    });
    out
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn targets(home: &Path) -> Vec<Target> {
    let config = home.join(".config");
    let mut out: Vec<Target> = [
        "google-chrome",
        "chromium",
        "microsoft-edge",
        "BraveSoftware/Brave-Browser",
    ]
    .iter()
    .map(|b| Target {
        requires: config.join(b),
        dir: config.join(b).join("NativeMessagingHosts"),
        flavor: Flavor::Chromium,
    })
    .collect();
    out.push(Target {
        requires: home.join(".mozilla"),
        dir: home.join(".mozilla/native-messaging-hosts"),
        flavor: Flavor::Firefox,
    });
    out
}

/// Writes the manifests into every target whose browser is present. Returns
/// the files it wrote.
#[cfg(unix)]
pub fn install_unix(targets: &[Target], host: &Path) -> io::Result<Vec<PathBuf>> {
    let mut written = Vec::new();
    for target in targets.iter().filter(|t| t.requires.is_dir()) {
        let path = target.dir.join(format!("{HOST_NAME}.json"));
        if write_if_changed(&path, &manifest(target.flavor, host))? {
            written.push(path);
        }
    }
    Ok(written)
}

/// Writes the manifest files into `data_dir` and points the registry keys of
/// Chrome, Chromium, Edge, Brave and Firefox at them.
#[cfg(windows)]
pub fn install_windows(data_dir: &Path, host: &Path) -> io::Result<Vec<PathBuf>> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    const CHROMIUM_KEYS: [&str; 4] = [
        r"Software\Google\Chrome",
        r"Software\Chromium",
        r"Software\Microsoft\Edge",
        r"Software\BraveSoftware\Brave-Browser",
    ];
    const FIREFOX_KEY: &str = r"Software\Mozilla";

    let dir = data_dir.join("native-messaging");
    let mut written = Vec::new();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for (flavor, keys) in [
        (Flavor::Chromium, &CHROMIUM_KEYS[..]),
        (Flavor::Firefox, &[FIREFOX_KEY][..]),
    ] {
        let file = dir.join(match flavor {
            Flavor::Chromium => format!("{HOST_NAME}.chromium.json"),
            Flavor::Firefox => format!("{HOST_NAME}.firefox.json"),
        });
        if write_if_changed(&file, &manifest(flavor, host))? {
            written.push(file.clone());
        }
        let value = file.to_string_lossy().into_owned();
        for key in keys {
            let path = format!(r"{key}\NativeMessagingHosts\{HOST_NAME}");
            let (reg, _) = hkcu.create_subkey(&path)?;
            let current: io::Result<String> = reg.get_value("");
            if current.ok().as_deref() != Some(value.as_str()) {
                reg.set_value("", &value)?;
                written.push(PathBuf::from(format!(r"HKCU\{path}")));
            }
        }
    }
    Ok(written)
}

/// Registers the host for all browsers of this system.
pub fn install(home: &Path, data_dir: &Path) -> io::Result<Vec<PathBuf>> {
    let host = host_binary(data_dir)?;
    #[cfg(windows)]
    {
        let _ = home;
        install_windows(data_dir, &host)
    }
    #[cfg(unix)]
    {
        let _ = data_dir;
        install_unix(&targets(home), &host)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chromium_manifest() {
        let m: serde_json::Value =
            serde_json::from_str(&manifest(Flavor::Chromium, Path::new("/opt/adt/adt-host"))).unwrap();
        assert_eq!(m["name"], HOST_NAME);
        assert_eq!(m["type"], "stdio");
        assert_eq!(m["path"], "/opt/adt/adt-host");
        assert_eq!(
            m["allowed_origins"],
            json!(["chrome-extension://cmolabkbegnfbomhhbalopppbicghidb/"])
        );
        assert!(m.get("allowed_extensions").is_none());
    }

    #[test]
    fn firefox_manifest() {
        let m: serde_json::Value =
            serde_json::from_str(&manifest(Flavor::Firefox, Path::new("/opt/adt/adt-host"))).unwrap();
        assert_eq!(m["allowed_extensions"], json!([FIREFOX_EXTENSION_ID]));
        assert!(m.get("allowed_origins").is_none());
    }

    #[test]
    fn host_name_is_valid_for_chrome() {
        // lowercase alphanumerics, underscores and single dots, not at the ends
        assert!(HOST_NAME
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.'));
        assert!(!HOST_NAME.starts_with('.') && !HOST_NAME.ends_with('.') && !HOST_NAME.contains(".."));
    }

    #[cfg(unix)]
    #[test]
    fn installs_only_for_present_browsers_and_fixes_wrong_paths() {
        let home = std::env::temp_dir().join(format!("adt-nmh-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let targets = targets(&home);
        let chrome = &targets[0];
        let firefox = targets.last().unwrap();
        fs::create_dir_all(&chrome.requires).unwrap();
        fs::create_dir_all(&firefox.requires).unwrap();

        let host = Path::new("/Applications/ADT.app/Contents/MacOS/adt-host");
        let written = install_unix(&targets, host).unwrap();
        assert_eq!(written.len(), 2);
        assert!(chrome.dir.join("com.antidoomscroll.timer.json").is_file());
        assert!(firefox.dir.join("com.antidoomscroll.timer.json").is_file());
        // Browsers that were never used get nothing.
        assert!(!targets[1].requires.exists());

        // Second start: nothing to do.
        assert!(install_unix(&targets, host).unwrap().is_empty());
        // App moved: the manifests are rewritten.
        let moved = Path::new("/Users/x/Applications/ADT.app/Contents/MacOS/adt-host");
        assert_eq!(install_unix(&targets, moved).unwrap().len(), 2);
        let text = fs::read_to_string(chrome.dir.join("com.antidoomscroll.timer.json")).unwrap();
        assert!(text.contains("/Users/x/Applications/"));
        fs::remove_dir_all(&home).unwrap();
    }
}
