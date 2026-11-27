use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

#[derive(Clone, Debug)]
pub struct BrowserExtStatus {
    pub name: &'static str,
    pub extensions_url: &'static str,
    pub browser_found: bool,
    pub installed: bool,
    pub enabled: bool,
    pub exe_path: Option<PathBuf>,
}

#[derive(Clone, Debug, Default)]
pub struct ExtensionReport {
    pub ext_dir: Option<PathBuf>,
    pub browsers: Vec<BrowserExtStatus>,
}

impl ExtensionReport {
    pub fn any_installed(&self) -> bool {
        self.browsers.iter().any(|b| b.installed)
    }

    pub fn primary_missing_browser(&self) -> Option<&BrowserExtStatus> {
        self.browsers.iter().find(|b| b.browser_found && !b.installed)
    }
}

fn clean_windows_path(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        p
    }
}

pub fn resolve_extension_dir() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("extension"));
    }
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().skip(1).take(4) {
            candidates.push(ancestor.join("extension"));
        }
    }
    for cand in candidates {
        if cand.join("manifest.json").is_file() {
            let resolved = std::fs::canonicalize(&cand).unwrap_or(cand);
            return Some(clean_windows_path(resolved));
        }
    }
    None
}

fn normalize_path_str(s: &str) -> String {
    s.trim()
        .trim_start_matches(r"\\?\")
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

fn find_browser_exe(rel_paths: &[&str]) -> Option<PathBuf> {
    let roots = [
        std::env::var_os("ProgramFiles").map(PathBuf::from),
        std::env::var_os("ProgramFiles(x86)").map(PathBuf::from),
        dirs::data_local_dir(),
    ];
    for root in roots.into_iter().flatten() {
        for rel in rel_paths {
            let cand = root.join(rel);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

fn manifest_on_disk_is_addm(ext_path_str: &str) -> bool {
    let manifest_path = Path::new(ext_path_str).join("manifest.json");
    let Ok(text) = std::fs::read_to_string(manifest_path) else {
        return false;
    };
    let Ok(val) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    val.get("name")
        .and_then(|n| n.as_str())
        .map(|n| n.to_lowercase().contains("ad-dm"))
        .unwrap_or(false)
}

fn check_profile_prefs(prefs_path: &Path, target_ext_norm: Option<&str>) -> Option<bool> {
    let text = std::fs::read_to_string(prefs_path).ok()?;
    let root: Value = serde_json::from_str(&text).ok()?;
    let settings = root
        .get("extensions")?
        .get("settings")?
        .as_object()?;

    for (_id, info) in settings {
        let name_match = info
            .get("manifest")
            .and_then(|m| m.get("name"))
            .and_then(|n| n.as_str())
            .map(|n| n.to_lowercase().contains("ad-dm"))
            .unwrap_or(false);

        let raw_path = info.get("path").and_then(|p| p.as_str());
        let path_match = match (target_ext_norm, raw_path) {
            (Some(target), Some(p)) => normalize_path_str(p) == target,
            _ => false,
        };
        let disk_manifest_match = !name_match
            && !path_match
            && raw_path.map(manifest_on_disk_is_addm).unwrap_or(false);

        if name_match || path_match || disk_manifest_match {
            let state_ok = info.get("state").and_then(|s| s.as_i64()).unwrap_or(1) == 1;
            let no_disable_reasons = info
                .get("disable_reasons")
                .and_then(|d| d.as_array())
                .map(|a| a.is_empty())
                .unwrap_or(true);
            return Some(state_ok && no_disable_reasons);
        }
    }
    None
}

fn scan_browser(
    name: &'static str,
    extensions_url: &'static str,
    user_data_rel: &str,
    exe_rels: &[&str],
    target_ext_norm: Option<&str>,
) -> BrowserExtStatus {
    let exe_path = find_browser_exe(exe_rels);
    let user_data_dir = dirs::data_local_dir().map(|d| d.join(user_data_rel));
    let dir_exists = user_data_dir.as_ref().map(|d| d.is_dir()).unwrap_or(false);
    let browser_found = dir_exists || exe_path.is_some();

    let mut installed = false;
    let mut enabled = false;

    if let Some(ud) = user_data_dir.filter(|d| d.is_dir()) {
        if let Ok(entries) = std::fs::read_dir(&ud) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                for pref_file in ["Secure Preferences", "Preferences"] {
                    let prefs = p.join(pref_file);
                    if prefs.is_file() {
                        if let Some(is_enabled) = check_profile_prefs(&prefs, target_ext_norm) {
                            installed = true;
                            if is_enabled {
                                enabled = true;
                            }
                        }
                    }
                }
            }
        }
    }

    BrowserExtStatus {
        name,
        extensions_url,
        browser_found,
        installed,
        enabled,
        exe_path,
    }
}

pub fn detect_extensions() -> ExtensionReport {
    let ext_dir = resolve_extension_dir();
    let target_norm = ext_dir
        .as_ref()
        .map(|p| normalize_path_str(&p.to_string_lossy()));
    let target_ref = target_norm.as_deref();

    let browsers = vec![
        scan_browser(
            "Google Chrome",
            "chrome://extensions",
            r"Google\Chrome\User Data",
            &[r"Google\Chrome\Application\chrome.exe"],
            target_ref,
        ),
        scan_browser(
            "Microsoft Edge",
            "edge://extensions",
            r"Microsoft\Edge\User Data",
            &[r"Microsoft\Edge\Application\msedge.exe"],
            target_ref,
        ),
        scan_browser(
            "Brave",
            "brave://extensions",
            r"BraveSoftware\Brave-Browser\User Data",
            &[r"BraveSoftware\Brave-Browser\Application\brave.exe"],
            target_ref,
        ),
    ];

    ExtensionReport { ext_dir, browsers }
}

pub fn copy_extension_path(ext_dir: Option<&Path>) -> bool {
    let Some(dir) = ext_dir else {
        return false;
    };
    if let Ok(mut cb) = arboard::Clipboard::new() {
        return cb.set_text(dir.to_string_lossy().to_string()).is_ok();
    }
    false
}

pub fn open_extension_folder(ext_dir: Option<&Path>) {
    if let Some(dir) = ext_dir {
        let _ = Command::new("explorer").arg(dir).spawn();
    } else {
        let _ = Command::new("explorer").arg("extension").spawn();
    }
}

pub fn open_browser_extensions_setup(browser: &BrowserExtStatus, ext_dir: Option<&Path>) -> bool {
    let copied = copy_extension_path(ext_dir);
    if let Some(exe) = &browser.exe_path {
        let _ = Command::new(exe).arg(browser.extensions_url).spawn();
    } else {
        open_extension_folder(ext_dir);
    }
    copied
}
