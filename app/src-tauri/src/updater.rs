//! Updates of the app from its GitHub releases, the way cs2metal's launcher does it.
//!
//! - **Check:** one anonymous request to the GitHub API (`/releases/latest`, or the
//!   last ten releases when pre-releases are wanted). Nothing about the user or the
//!   Mac is sent. `COLAI_RELEASES_API` replaces the address, for testing.
//! - **Install** (always on request): download `Colai-<version>.zip` and `SHA256SUMS`,
//!   check the checksum, unpack, check that the app inside has this app's bundle id and
//!   the release's version, and that it satisfies this app's code-signing requirement
//!   (when this app is signed with a certificate). The old app goes to the Trash, so an
//!   update can be undone by hand; then the new one starts.
//!
//! Network and disk work runs on a background thread; state changes are published to
//! the UI (`colai://update`) and the menu from the main thread.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use colai_platform::Platform;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};

use crate::i18n::{t, t_args};
use crate::shell;

pub const REPOSITORY: &str = "jhenrique09/colai";
const BUNDLE_ID: &str = "dev.colai.app";
const USER_AGENT: &str = "Colai-Updater";
pub const AUTO_CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
pub const FIRST_AUTO_CHECK: Duration = Duration::from_secs(20);
const MAX_ARCHIVE: u64 = 300 * 1024 * 1024;

// ----- versions -----

/// `v1.2.3`, `1.2.3-beta.2`: compared as semantic versioning does (`1.2` = `1.2.0`).
#[derive(Debug, Clone)]
pub struct Version {
    numbers: Vec<u64>,
    pre: Vec<String>,
}

impl Version {
    pub fn parse(text: &str) -> Option<Version> {
        let t = text.trim();
        let t = t.strip_prefix(['v', 'V']).unwrap_or(t);
        let t = t.split('+').next()?;
        let (core, pre) = match t.split_once('-') {
            Some((c, p)) => (c, p.split('.').map(str::to_owned).collect()),
            None => (t, Vec::new()),
        };
        let numbers = core
            .split('.')
            .map(|n| n.parse::<u64>().ok())
            .collect::<Option<Vec<_>>>()?;
        if numbers.is_empty() || numbers.len() > 4 {
            return None;
        }
        Some(Version { numbers, pre })
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == std::cmp::Ordering::Equal
    }
}

impl Eq for Version {}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        let len = self.numbers.len().max(other.numbers.len()).max(3);
        for i in 0..len {
            let a = self.numbers.get(i).copied().unwrap_or(0);
            let b = other.numbers.get(i).copied().unwrap_or(0);
            if a != b {
                return a.cmp(&b);
            }
        }
        // A pre-release comes before its release.
        match (self.pre.is_empty(), other.pre.is_empty()) {
            (true, false) => return Ordering::Greater,
            (false, true) => return Ordering::Less,
            _ => {}
        }
        for (a, b) in self.pre.iter().zip(&other.pre) {
            let ord = match (a.parse::<u64>(), b.parse::<u64>()) {
                (Ok(x), Ok(y)) => x.cmp(&y),
                (Ok(_), Err(_)) => Ordering::Less,
                (Err(_), Ok(_)) => Ordering::Greater,
                _ => a.cmp(b),
            };
            if ord != Ordering::Equal {
                return ord;
            }
        }
        self.pre.len().cmp(&other.pre.len())
    }
}

// ----- releases -----

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub body: Option<String>,
    pub html_url: String,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
}

impl Release {
    pub fn version(&self) -> Option<Version> {
        Version::parse(&self.tag_name)
    }

    fn version_text(&self) -> String {
        self.tag_name.trim_start_matches(['v', 'V']).to_owned()
    }

    /// The app, zipped by ditto: `Colai-<version>.zip`.
    fn archive(&self) -> Option<&Asset> {
        self.assets
            .iter()
            .find(|a| a.name.starts_with("Colai-") && a.name.ends_with(".zip"))
    }

    fn checksums(&self) -> Option<&Asset> {
        self.assets.iter().find(|a| a.name == "SHA256SUMS")
    }
}

/// The newest release newer than `current` that carries an archive and its checksums.
pub fn pick(releases: Vec<Release>, current: &Version, prereleases: bool) -> Option<Release> {
    releases
        .into_iter()
        .filter(|r| !r.draft && (prereleases || !r.prerelease))
        .filter(|r| r.archive().is_some() && r.checksums().is_some())
        .filter_map(|r| r.version().map(|v| (v, r)))
        .filter(|(v, _)| v > current)
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, r)| r)
}

/// The expected SHA-256 of `name` in a `shasum -a 256` listing.
pub fn expected_sum(listing: &str, name: &str) -> Option<String> {
    listing.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        (file == name && hash.len() == 64).then(|| hash.to_ascii_lowercase())
    })
}

// ----- state -----

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate {
        checked_at_ms: u64,
    },
    Available {
        version: String,
        notes: String,
        url: String,
        prerelease: bool,
    },
    Installing {
        version: String,
        /// 0..1 while downloading; `None` while checking and unpacking.
        fraction: Option<f64>,
    },
    Failed {
        message: String,
    },
}

struct Shared {
    state: UpdateState,
    release: Option<Release>,
    /// Versions the user was already told about.
    notified: Vec<String>,
    busy: bool,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared {
    state: UpdateState::Idle,
    release: None,
    notified: Vec::new(),
    busy: false,
});

fn lock() -> std::sync::MutexGuard<'static, Shared> {
    SHARED.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn state() -> UpdateState {
    lock().state.clone()
}

fn set_state(app: &AppHandle, state: UpdateState) {
    lock().state = state.clone();
    let _ = app.emit("colai://update", &state);
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || crate::tray::set_update(&handle, &state));
}

pub fn current_version(app: &AppHandle) -> Version {
    Version::parse(&app.package_info().version.to_string()).unwrap_or(Version {
        numbers: vec![0],
        pre: Vec::new(),
    })
}

/// The `.app` this process runs from.
pub fn app_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let bundle = exe.parent()?.parent()?.parent()?.to_path_buf();
    (bundle.extension()? == "app").then_some(bundle)
}

/// Whether this copy can replace itself: a release build, in a writable folder (not
/// the disk image, not a translocated copy).
pub fn can_self_update() -> bool {
    if cfg!(debug_assertions) {
        return false;
    }
    let Some(app) = app_bundle() else {
        return false;
    };
    let text = app.to_string_lossy();
    if text.contains("/AppTranslocation/") || text.starts_with("/Volumes/") {
        return false;
    }
    app.parent().is_some_and(writable)
}

fn writable(dir: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `c` is a valid NUL-terminated path for the duration of the call.
    unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 }
}

// ----- network -----

#[derive(Debug)]
enum Failure {
    Network(String),
    NotWritable,
    Checksum,
    WrongApp,
    Signature,
    Install(String),
}

impl Failure {
    fn message(&self) -> String {
        match self {
            Failure::Network(e) => t_args("update-error-network", &[("error", e.clone())]),
            Failure::NotWritable => t("update-error-not-writable"),
            Failure::Checksum => t("update-error-checksum"),
            Failure::WrongApp => t("update-error-wrong-app"),
            Failure::Signature => t("update-error-signature"),
            Failure::Install(e) => t_args("update-error-install", &[("error", e.clone())]),
        }
    }
}

fn api_base() -> String {
    std::env::var("COLAI_RELEASES_API")
        .unwrap_or_else(|_| format!("https://api.github.com/repos/{REPOSITORY}/releases"))
}

fn get(url: &str) -> Result<ureq::http::Response<ureq::Body>, Failure> {
    ureq::get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| Failure::Network(e.to_string()))
}

fn get_text(url: &str) -> Result<String, Failure> {
    get(url)?
        .body_mut()
        .read_to_string()
        .map_err(|e| Failure::Network(e.to_string()))
}

fn fetch_releases(prereleases: bool) -> Result<Vec<Release>, Failure> {
    let base = api_base();
    if prereleases {
        let text = get_text(&format!("{base}?per_page=10"))?;
        return serde_json::from_str(&text).map_err(|e| Failure::Network(e.to_string()));
    }
    match ureq::get(&format!("{base}/latest"))
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/vnd.github+json")
        .call()
    {
        Ok(mut resp) => {
            let text = resp
                .body_mut()
                .read_to_string()
                .map_err(|e| Failure::Network(e.to_string()))?;
            let release: Release =
                serde_json::from_str(&text).map_err(|e| Failure::Network(e.to_string()))?;
            Ok(vec![release])
        }
        // No release published yet.
        Err(ureq::Error::StatusCode(404)) => Ok(Vec::new()),
        Err(e) => Err(Failure::Network(e.to_string())),
    }
}

fn download(url: &str, to: &Path, progress: impl Fn(Option<f64>)) -> Result<(), Failure> {
    let mut resp = get(url)?;
    let total: Option<u64> = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok());
    let mut reader = resp.body_mut().with_config().limit(MAX_ARCHIVE).reader();
    let mut file = std::fs::File::create(to).map_err(|e| Failure::Install(e.to_string()))?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut received: u64 = 0;
    let mut last_step = u64::MAX;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| Failure::Network(e.to_string()))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| Failure::Install(e.to_string()))?;
        received += n as u64;
        if let Some(total) = total.filter(|t| *t > 0) {
            let step = received * 50 / total; // every 2%
            if step != last_step {
                last_step = step;
                progress(Some((received as f64 / total as f64).min(1.0)));
            }
        }
    }
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String, Failure> {
    let mut file = std::fs::File::open(path).map_err(|e| Failure::Install(e.to_string()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| Failure::Install(e.to_string()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

// ----- checking -----

/// Looks for a newer release in the background. `manual` reports "up to date" and
/// errors to the user; automatic checks stay quiet unless something new turns up.
pub fn check(app: &AppHandle, manual: bool) {
    {
        let mut s = lock();
        if s.busy {
            return;
        }
        s.busy = true;
    }
    let prereleases = shell::engine()
        .map(|e| e.config().updates.prereleases)
        .unwrap_or(false);
    if manual {
        set_state(app, UpdateState::Checking);
    }
    let current = current_version(app);
    let app = app.clone();
    std::thread::spawn(move || {
        let result = fetch_releases(prereleases).map(|r| pick(r, &current, prereleases));
        lock().busy = false;
        match result {
            Ok(Some(release)) => {
                let version = release.version_text();
                tracing::info!(%version, "update available");
                let state = UpdateState::Available {
                    version: version.clone(),
                    notes: release.body.clone().unwrap_or_default(),
                    url: release.html_url.clone(),
                    prerelease: release.prerelease,
                };
                let first_time = {
                    let mut s = lock();
                    s.release = Some(release);
                    if s.notified.contains(&version) {
                        false
                    } else {
                        s.notified.push(version.clone());
                        true
                    }
                };
                set_state(&app, state);
                if first_time || manual {
                    shell::notify(
                        &t("notify-update-available-title"),
                        &t_args("notify-update-available-body", &[("version", version)]),
                    );
                }
            }
            Ok(None) => {
                lock().release = None;
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis() as u64);
                tracing::info!(manual, "up to date");
                set_state(&app, UpdateState::UpToDate { checked_at_ms: now });
                if manual {
                    shell::notify(&t("app-name"), &t("notify-update-none"));
                }
            }
            Err(e) => {
                tracing::warn!("update check failed: {e:?}");
                if manual {
                    shell::notify(&t("notify-update-failed-title"), &e.message());
                    set_state(
                        &app,
                        UpdateState::Failed {
                            message: e.message(),
                        },
                    );
                }
            }
        }
    });
}

/// Checks now and then every few hours, while `updates.check_automatically` is on.
pub fn schedule_automatic(delay: Duration) {
    let Ok(engine) = shell::engine() else { return };
    engine.platform().schedule(
        delay,
        Box::new(|| {
            if let Ok(engine) = shell::engine()
                && engine.config().updates.check_automatically
                && let Some(app) = shell::app()
            {
                check(app, false);
            }
            schedule_automatic(AUTO_CHECK_EVERY);
        }),
    );
}

// ----- installing -----

/// Installs the available release and restarts into it. Opens the release page
/// instead when this copy can't replace itself (a debug build, or run from the disk
/// image).
pub fn install(app: &AppHandle) {
    let release = {
        let mut s = lock();
        if s.busy {
            return;
        }
        let Some(release) = s.release.clone() else {
            return;
        };
        s.busy = true;
        release
    };
    if !can_self_update() {
        lock().busy = false;
        open_release_page(app);
        return;
    }
    let Some(bundle) = app_bundle() else {
        lock().busy = false;
        return;
    };
    let version = release.version_text();
    set_state(
        app,
        UpdateState::Installing {
            version: version.clone(),
            fraction: None,
        },
    );
    let app = app.clone();
    std::thread::spawn(move || {
        let progress = {
            let app = app.clone();
            let version = version.clone();
            move |fraction| {
                set_state(
                    &app,
                    UpdateState::Installing {
                        version: version.clone(),
                        fraction,
                    },
                )
            }
        };
        let result = replace(&bundle, &release, progress);
        lock().busy = false;
        match result {
            Ok(()) => {
                tracing::info!(%version, "update installed, restarting");
                relaunch(&bundle);
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || handle.exit(0));
            }
            Err(e) => {
                tracing::error!("update failed: {e:?}");
                let message = e.message();
                set_state(
                    &app,
                    UpdateState::Failed {
                        message: message.clone(),
                    },
                );
                shell::notify(&t("notify-update-failed-title"), &message);
            }
        }
    });
}

fn run(cmd: &str, args: &[&str]) -> Result<String, Failure> {
    let out = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|e| Failure::Install(e.to_string()))?;
    if !out.status.success() {
        return Err(Failure::Install(format!(
            "{cmd} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    Ok(text)
}

fn plist_value(app: &Path, key: &str) -> Option<String> {
    let plist = app.join("Contents/Info.plist");
    let out = Command::new("/usr/bin/plutil")
        .args(["-extract", key, "raw", "-o", "-"])
        .arg(&plist)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// This app's designated requirement, unless it is signed ad hoc (then there is no
/// identity to compare with).
fn designated_requirement(app: &Path) -> Option<String> {
    let text = run("/usr/bin/codesign", &["-d", "-r-", &app.to_string_lossy()]).ok()?;
    let req = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("designated => "))?
        .trim()
        .to_owned();
    (!req.starts_with("cdhash")).then_some(req)
}

fn replace(
    bundle: &Path,
    release: &Release,
    progress: impl Fn(Option<f64>),
) -> Result<(), Failure> {
    let archive = release.archive().ok_or(Failure::WrongApp)?;
    let sums = release.checksums().ok_or(Failure::WrongApp)?;
    let parent = bundle.parent().ok_or(Failure::NotWritable)?;
    if !writable(parent) {
        return Err(Failure::NotWritable);
    }
    // On the app's own volume, so the final move is a rename.
    let work = parent.join(format!(".colai-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|_| Failure::NotWritable)?;
    let result = (|| {
        let listing = get_text(&sums.browser_download_url)?;
        let expected = expected_sum(&listing, &archive.name).ok_or(Failure::Checksum)?;
        let zip = work.join(&archive.name);
        download(&archive.browser_download_url, &zip, &progress)?;
        progress(None);
        if sha256_file(&zip)? != expected {
            return Err(Failure::Checksum);
        }

        let unpacked = work.join("unpacked");
        run(
            "/usr/bin/ditto",
            &[
                "-x",
                "-k",
                &zip.to_string_lossy(),
                &unpacked.to_string_lossy(),
            ],
        )?;
        let new = std::fs::read_dir(&unpacked)
            .map_err(|e| Failure::Install(e.to_string()))?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "app"))
            .ok_or(Failure::WrongApp)?;
        let id = plist_value(&new, "CFBundleIdentifier");
        let version =
            plist_value(&new, "CFBundleShortVersionString").and_then(|v| Version::parse(&v));
        if id.as_deref() != Some(BUNDLE_ID) || version != release.version() {
            return Err(Failure::WrongApp);
        }

        let new_path = new.to_string_lossy().into_owned();
        run(
            "/usr/bin/codesign",
            &["--verify", "--deep", "--strict", &new_path],
        )
        .map_err(|_| Failure::Signature)?;
        if let Some(req) = designated_requirement(bundle) {
            run(
                "/usr/bin/codesign",
                &["--verify", "-R", &format!("={req}"), &new_path],
            )
            .map_err(|_| Failure::Signature)?;
        }
        let _ = run(
            "/usr/bin/xattr",
            &["-dr", "com.apple.quarantine", &new_path],
        );

        let trashed = trash(bundle).map_err(Failure::Install)?;
        if let Err(e) = std::fs::rename(&new, bundle) {
            if let Some(trashed) = trashed {
                let _ = std::fs::rename(trashed, bundle);
            }
            return Err(Failure::Install(e.to_string()));
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&work);
    result
}

/// Moves `path` to the Trash; returns where it went.
fn trash(path: &Path) -> Result<Option<PathBuf>, String> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    let mut resulting: Option<objc2::rc::Retained<NSURL>> = None;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, Some(&mut resulting))
        .map_err(|e| e.localizedDescription().to_string())?;
    Ok(resulting
        .and_then(|u| u.path())
        .map(|p| PathBuf::from(p.to_string())))
}

/// Starts `bundle` once this process has ended.
fn relaunch(bundle: &Path) {
    let script = "while /bin/kill -0 \"$1\" 2>/dev/null; do /bin/sleep 0.2; done; \
                  /usr/bin/open \"$2\" --args --after-update";
    let _ = Command::new("/bin/sh")
        .args(["-c", script, "sh", &std::process::id().to_string()])
        .arg(bundle)
        .spawn();
}

pub fn open_release_page(app: &AppHandle) {
    let url = lock()
        .release
        .as_ref()
        .map(|r| r.html_url.clone())
        .unwrap_or_else(|| format!("https://github.com/{REPOSITORY}/releases/latest"));
    tracing::info!("opening the release page");
    let _ = app;
    let _ = Command::new("/usr/bin/open").arg(url).spawn();
}

/// After `--after-update`: says which version is now running.
pub fn announce_if_updated(app: &AppHandle) {
    if std::env::args().any(|a| a == "--after-update") {
        let version = app.package_info().version.to_string();
        shell::notify(
            &t("app-name"),
            &t_args("notify-updated", &[("version", version)]),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn versions_compare_like_semver() {
        assert!(v("0.2.0") > v("0.1.9"));
        assert!(v("v1.0.0") > v("1.0.0-rc.1"));
        assert!(v("1.0.0-beta.2") < v("1.0.0-beta.10"));
        assert!(v("1.0.0-alpha") < v("1.0.0-beta"));
        assert_eq!(v("1.2"), v("1.2.0"));
        assert!(Version::parse("nightly").is_none());
    }

    fn release(tag: &str, prerelease: bool) -> Release {
        Release {
            tag_name: tag.into(),
            body: None,
            html_url: format!("https://github.com/x/y/releases/tag/{tag}"),
            prerelease,
            draft: false,
            assets: vec![
                Asset {
                    name: format!("Colai-{}.zip", tag.trim_start_matches('v')),
                    browser_download_url: "https://example.com/a.zip".into(),
                },
                Asset {
                    name: "SHA256SUMS".into(),
                    browser_download_url: "https://example.com/SHA256SUMS".into(),
                },
            ],
        }
    }

    #[test]
    fn picks_the_newest_eligible_release() {
        let all = || {
            vec![
                release("v0.2.0", false),
                release("v0.3.0-beta.1", true),
                release("v0.1.0", false),
            ]
        };
        let current = v("0.1.0");
        assert_eq!(pick(all(), &current, false).unwrap().tag_name, "v0.2.0");
        assert_eq!(
            pick(all(), &current, true).unwrap().tag_name,
            "v0.3.0-beta.1"
        );
        assert!(pick(all(), &v("0.2.0"), false).is_none());
        let mut no_zip = release("v9.0.0", false);
        no_zip.assets.retain(|a| a.name == "SHA256SUMS");
        assert!(pick(vec![no_zip], &current, false).is_none());
    }

    #[test]
    fn reads_shasum_listings() {
        let sum = "a".repeat(64);
        let listing = format!(
            "{sum}  Colai-0.2.0.dmg\n{}  Colai-0.2.0.zip\n",
            "B".repeat(64)
        );
        assert_eq!(
            expected_sum(&listing, "Colai-0.2.0.zip"),
            Some("b".repeat(64))
        );
        assert_eq!(expected_sum(&listing, "Colai-0.2.0.dmg"), Some(sum));
        assert_eq!(expected_sum(&listing, "other.zip"), None);
    }
}
