//! FORK(app-update): the app's built-in updater (`src/update.rs`) for the
//! fork's everyday Mac build. Upstream's updater installs upstream's builds
//! from releases.herdr.dev and only in a release build (`HERDR_APP_RELEASE`,
//! which also turns on upstream's telemetry, so the fork never sets it).
//! Here, an installed fork daily build (bundle id `dev.herdr.app.browser-daily`,
//! as `fork-mac-build.yml` signs it) checks the fork's own feed instead:
//! `latest.json` on the release `app-latest`, which
//! `.github/workflows/fork-app-latest.yml` moves only to a build that passed
//! CI and its attestation check. Each fork build carries its own version
//! (`scripts/fork/stamp-version`), so upstream's version compare works.
//!
//! A download is installed only when it is signed by the fork's Developer ID
//! team with that bundle id (the same requirement the sign job checks), on top
//! of upstream's sha256 and signature checks. herdr-core updates are
//! unchanged: they still come from upstream (`checks_core`).

use std::path::Path;
use std::sync::OnceLock;

/// The fork's feed. Public repo: no token needed.
pub const MANIFEST_URL: &str =
    "https://github.com/cameronsjo/herdr-app/releases/download/app-latest/latest.json";
/// The bundle id and Developer ID team of the fork's signed daily build.
pub const DAILY_ID: &str = "dev.herdr.app.browser-daily";
pub const TEAM: &str = "5H883FMW6H";

/// `codesign -R` requirement: a Developer ID Application certificate from
/// Apple, of the fork's team, for the daily bundle id. A copy of the one in
/// `fork-mac-build.yml`'s sign job.
pub fn requirement() -> String {
    format!(
        "=anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"{TEAM}\" and identifier \"{DAILY_ID}\""
    )
}

/// This app is the fork's installed daily build, so it updates from the
/// fork's feed. Read once. Off for an isolated dev run (its own app home),
/// as `checks_core` does.
pub fn enabled(root: Option<&Path>) -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        cfg!(target_os = "macos")
            && cfg!(feature = "browser-pane")
            && std::env::var_os("HERDR_APP_HOME").is_none()
            && root.and_then(bundle_id).as_deref() == Some(DAILY_ID)
    })
}

/// The manifest to read: the fork's feed when [`enabled`], else upstream's.
pub fn manifest_url(root: Option<&Path>, upstream: String) -> String {
    if enabled(root) {
        MANIFEST_URL.to_owned()
    } else {
        upstream
    }
}

fn bundle_id(root: &Path) -> Option<String> {
    let out = std::process::Command::new("/usr/libexec/PlistBuddy")
        .args(["-c", "Print :CFBundleIdentifier"])
        .arg(root.join("Contents/Info.plist"))
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Refuses a downloaded app that isn't the fork's signed daily build. Runs
/// before upstream's own signature handling, which would otherwise re-sign an
/// ad hoc build. Does nothing for upstream's own updates.
pub fn check_download(root: Option<&Path>, app: &Path) -> Result<(), String> {
    if !enabled(root) {
        return Ok(());
    }
    let out = std::process::Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict", "-R"])
        .arg(requirement())
        .arg(app)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("codesign: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "the download is not the fork's build (Developer ID team {TEAM}, {DAILY_ID}): {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requirement_matches_the_sign_jobs_copy() {
        let yml = include_str!("../../.github/workflows/fork-mac-build.yml");
        let line = yml
            .lines()
            .find(|l| l.contains("codesign --verify --strict -R"))
            .expect("sign job requirement");
        let theirs = line
            .replace("\\\"", "\"")
            .replace("$TEAM", TEAM)
            .replace("$DAILY_ID", DAILY_ID);
        assert!(
            theirs.contains(&requirement()),
            "{theirs}\n!=\n{}",
            requirement()
        );
        assert!(yml.contains(&format!("DAILY_ID: {DAILY_ID}")));
        assert!(yml.contains(&format!("TEAM: {TEAM}")));
    }

    #[test]
    fn the_feed_is_the_release_fork_app_latest_moves() {
        let script = include_str!("../../scripts/fork/app-latest");
        assert!(script.contains("latest_tag=app-latest"));
        assert!(MANIFEST_URL.ends_with("/releases/download/app-latest/latest.json"));
    }

    #[test]
    fn off_without_a_daily_bundle() {
        // No bundle (a source build, Linux, tests): upstream's URL, no check.
        assert_eq!(manifest_url(None, "u".into()), "u");
        assert!(check_download(None, Path::new("/nonexistent")).is_ok());
    }
}
