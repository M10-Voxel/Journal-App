//! Updates. J-TerminaL asks GitHub for its newest release (the tags `j-terminal-v<VERSION>` of the Journal app's
//! repository), shortly after starting and then every few hours, while F1 → Allgemein → „Nach Updates suchen“ is on.
//! A newer one shows as a small key in the footer and at the top of the menu at the bottom left. Choosing it loads the
//! setup into the temporary folder and starts it silently (`/S /RUN`); J-TerminaL quits, the setup waits until the old
//! file is free, puts the new one in its place and starts it again. A portable EXE (not the installed one) opens the
//! release's page instead. On Linux and macOS the package for this system (`.tar.gz`, the zipped `.app`) is opened in
//! the browser to download; it is put in place by hand, as the first time.
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const REPOSITORY: &str = "M10-Voxel/Journal-App";
const TAG: &str = "j-terminal-v";
/// The first look a little after starting (the window and the journal come first), then this often.
const FIRST: Duration = Duration::from_secs(20);
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// A setup is a few MB; more than this is not one.
const SETUP_LIMIT: u64 = 200_000_000;

/// F1's switch, read by the thread that looks.
static ENABLED: AtomicBool = AtomicBool::new(true);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// `0.7.0`, as the tag has it.
    pub version: String,
    /// The download for this system: the setup on Windows, the package on Linux and macOS (none: only the page helps).
    pub setup: Option<String>,
    /// The release's page on GitHub.
    pub page: String,
}

/// `1.2.3` (a leading `v` and anything after a `-` or `+` left out) as numbers to compare.
pub fn version(text: &str) -> Option<[u64; 3]> {
    let text = text.trim().trim_start_matches('v');
    let core = text.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|part| part.parse::<u64>().ok());
    let found = [parts.next()??, parts.next().unwrap_or(Some(0))?, parts.next().unwrap_or(Some(0))?];
    parts.next().is_none().then_some(found)
}

/// How this system's download is named after `J-TerminaL-<VERSION>` (the release workflow's names).
pub const PACKAGE: &str = if cfg!(windows) { "-Setup.exe" }
    else if cfg!(all(target_os = "macos", target_arch = "aarch64")) { "-macos-arm64.zip" }
    else if cfg!(target_os = "macos") { "-macos-x64.zip" }
    else { "-linux-x64.tar.gz" };

/// This program's version.
pub fn current() -> &'static str { env!("CARGO_PKG_VERSION") }

/// The newest of GitHub's list of releases (`/releases`, JSON) that is J-TerminaL's, published, not a pre-release and
/// newer than `running`.
pub fn newest(json: &str, running: &str) -> Option<Release> { newest_for(json, running, PACKAGE) }

fn newest_for(json: &str, running: &str, package: &str) -> Option<Release> {
    let running = version(running)?;
    let list: serde_json::Value = serde_json::from_str(json).ok()?;
    list.as_array()?.iter().filter_map(|release| {
        if release["draft"].as_bool() != Some(false) || release["prerelease"].as_bool() == Some(true) { return None; }
        let tag = release["tag_name"].as_str()?.strip_prefix(TAG)?;
        let number = version(tag).filter(|number| *number > running)?;
        let setup = release["assets"].as_array().and_then(|assets| assets.iter().find_map(|asset| {
            let name = asset["name"].as_str()?;
            (name.starts_with("J-TerminaL-") && name.ends_with(package)).then(|| asset["browser_download_url"].as_str().map(str::to_owned))?
        }));
        let page = release["html_url"].as_str().map_or_else(|| format!("https://github.com/{REPOSITORY}/releases/tag/{TAG}{tag}"), str::to_owned);
        Some((number, Release { version: tag.to_owned(), setup, page }))
    }).max_by_key(|(number, _)| *number).map(|(_, release)| release)
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .max_redirects(6)
        .user_agent("J-TerminaL")
        .build()
        .into()
}

/// Asks GitHub. None: nothing newer.
pub fn check() -> Result<Option<Release>, String> {
    let url = format!("https://api.github.com/repos/{REPOSITORY}/releases?per_page=50");
    let body = agent().get(&url).header("Accept", "application/vnd.github+json").call()
        .map_err(|error| error.to_string())?
        .body_mut().with_config().limit(5_000_000).read_to_string()
        .map_err(|error| error.to_string())?;
    Ok(newest(&body, current()))
}

/// Looks shortly after starting and then every few hours (only while the switch is on); `found` gets a newer release.
pub fn start(enabled: bool, found: impl Fn(Release) + Send + 'static) {
    ENABLED.store(enabled, Ordering::Relaxed);
    std::thread::spawn(move || {
        std::thread::sleep(FIRST);
        loop {
            if ENABLED.load(Ordering::Relaxed) {
                if let Ok(Some(release)) = check() { found(release); }
            }
            std::thread::sleep(EVERY);
        }
    });
}

/// F1's switch changed.
pub fn set_enabled(enabled: bool) { ENABLED.store(enabled, Ordering::Relaxed); }

/// Whether this program is the installed one (the setup can replace it), not a portable EXE somewhere else.
pub fn installed() -> bool {
    #[cfg(windows)]
    {
        let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\App Paths\j-terminal.exe");
        let Ok(path) = key.and_then(|key| key.get_value::<String, _>("")) else { return false };
        let same = |a: &std::path::Path, b: &std::path::Path| match (a.canonicalize(), b.canonicalize()) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        };
        std::env::current_exe().is_ok_and(|exe| same(&exe, std::path::Path::new(&path)))
    }
    #[cfg(not(windows))]
    { false }
}

/// Loads the setup into the temporary folder and starts it silently; it waits for J-TerminaL to quit, installs and
/// starts the new version. The caller quits right after.
pub fn install(release: &Release) -> Result<(), String> {
    let url = release.setup.as_deref().ok_or("no setup")?;
    let data = agent().get(url).call().map_err(|error| error.to_string())?
        .body_mut().with_config().limit(SETUP_LIMIT).read_to_vec().map_err(|error| error.to_string())?;
    // A Windows program starts with `MZ`; anything else (an error page) is not run.
    if !data.starts_with(b"MZ") { return Err("download is not a program".into()); }
    let folder = std::env::temp_dir().join("j-terminal-update");
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let setup = folder.join(format!("J-TerminaL-{}-Setup.exe", release.version));
    std::fs::write(&setup, data).map_err(|error| error.to_string())?;
    std::process::Command::new(&setup).args(["/S", "/RUN"]).spawn().map_err(|error| error.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_their_numbers() {
        assert_eq!(version("0.6.0"), Some([0, 6, 0]));
        assert_eq!(version("v1.10"), Some([1, 10, 0]));
        assert_eq!(version("0.7.0-beta.1"), Some([0, 7, 0]));
        assert_eq!(version("0.x"), None);
        assert_eq!(version("1.2.3.4"), None);
        assert!(version("0.10.0") > version("0.9.9"));
    }

    #[test]
    fn only_a_newer_published_terminal_release_is_offered() {
        let json = r#"[
            {"tag_name": "v4.2.0", "draft": false, "prerelease": false, "html_url": "app", "assets": []},
            {"tag_name": "j-terminal-v0.9.0", "draft": true, "prerelease": false, "html_url": "draft", "assets": []},
            {"tag_name": "j-terminal-v0.8.0", "draft": false, "prerelease": true, "html_url": "pre", "assets": []},
            {"tag_name": "j-terminal-v0.7.0", "draft": false, "prerelease": false, "html_url": "https://example.test/0.7.0",
             "assets": [{"name": "j-terminal.exe", "browser_download_url": "https://example.test/exe"},
                        {"name": "J-TerminaL-0.7.0-Setup.exe", "browser_download_url": "https://example.test/setup"}]},
            {"tag_name": "j-terminal-v0.6.1", "draft": false, "prerelease": false, "html_url": "old", "assets": []}
        ]"#;
        let found = newest_for(json, "0.6.0", "-Setup.exe").expect("0.7.0 is newer");
        assert_eq!(found, Release { version: "0.7.0".into(), setup: Some("https://example.test/setup".into()), page: "https://example.test/0.7.0".into() });
        assert_eq!(newest(json, "0.7.0"), None, "The same version is no update.");
        assert_eq!(newest_for(json, "0.6.0", "-linux-x64.tar.gz").unwrap().setup, None, "No Linux package in that one.");
        assert_eq!(newest(json, "0.10.0"), None);
        assert_eq!(newest("not json", "0.6.0"), None);
    }

    #[test]
    fn each_system_gets_its_own_package() {
        let json = r#"[{"tag_name": "j-terminal-v0.7.0", "draft": false, "prerelease": false, "html_url": "page", "assets": [
            {"name": "J-TerminaL-0.7.0-Setup.exe", "browser_download_url": "setup"},
            {"name": "J-TerminaL-0.7.0-linux-x64.tar.gz", "browser_download_url": "linux"},
            {"name": "J-TerminaL-0.7.0-macos-arm64.zip", "browser_download_url": "mac-arm"},
            {"name": "J-TerminaL-0.7.0-macos-x64.zip", "browser_download_url": "mac-intel"}]}]"#;
        let pick = |package| newest_for(json, "0.6.0", package).unwrap().setup.unwrap();
        assert_eq!(pick("-Setup.exe"), "setup");
        assert_eq!(pick("-linux-x64.tar.gz"), "linux");
        assert_eq!(pick("-macos-arm64.zip"), "mac-arm");
        assert_eq!(pick("-macos-x64.zip"), "mac-intel");
        assert_eq!(newest(json, "0.6.0").unwrap().setup.as_deref(), Some(if cfg!(windows) { "setup" } else if cfg!(target_os = "macos") {
            if cfg!(target_arch = "aarch64") { "mac-arm" } else { "mac-intel" } } else { "linux" }));
    }

    #[test]
    fn a_release_without_setup_still_has_its_page() {
        let json = r#"[{"tag_name": "j-terminal-v1.0.0", "draft": false, "prerelease": false, "assets": []}]"#;
        let found = newest(json, "0.6.0").unwrap();
        assert_eq!(found.setup, None);
        assert!(found.page.ends_with("/releases/tag/j-terminal-v1.0.0"));
    }
}
