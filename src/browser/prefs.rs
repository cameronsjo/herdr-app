//! FORK(browser): fork-specific browser preferences read from `settings.json`'s
//! optional `"browser"` object, so upstream's `Settings` / `Person` structs stay
//! untouched (`CLAUDE.md` § Merge-friendly by construction).

#![cfg_attr(not(all(target_os = "macos", feature = "browser-pane")), allow(dead_code))]

use serde::Deserialize;

/// How agent access turns on for `--profile agent` browser panes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentAccessMode {
    /// `--profile agent` panes start with agent access ON automatically;
    /// clicking the pane header button toggles without a modal dialog.
    #[default]
    Auto,
    /// Starts OFF; one click in the pane header turns it ON (no modal dialog).
    Click,
    /// Starts OFF; turning it ON requires the native macOS `NSAlert` dialog.
    Confirm,
}

/// One unpacked WebExtension configured under `settings.json` → `browser.extensions`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ExtensionEntry {
    /// Path to an unpacked WebExtension directory containing `manifest.json`.
    pub path: String,
    /// Optional explicit extension origin passed to native messaging hosts
    /// (for example `"chrome-extension://aeblfdkhhhdcdjpifhhbdiojplfjncoa/"`).
    pub native_origin: Option<String>,
}

/// Fork browser preferences from `settings.json`'s `"browser"` section.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct BrowserPrefs {
    /// How agent access turns on for agent-profile panes (`"auto"`, `"click"`, `"confirm"`).
    pub agent_access: AgentAccessMode,
    /// Whether to show the global bottom window strip while any browser has agent access ON.
    pub agent_strip: bool,
    /// On WebKit (macOS 14+), persist the isolated agent profile's cookies and storage
    /// across restarts using a named `WKWebsiteDataStore`.
    pub persistent_agent_profile: bool,
    /// On WebKit, attach a native `WKContentRuleList` that blocks third-party trackers.
    pub block_trackers: bool,
    /// On WebKit (macOS 15.4+), unpacked WebExtensions loaded on the person profile only.
    pub extensions: Vec<ExtensionEntry>,
    /// Where `browser.markdown` saves pages (`to: "file"` or `"doc"`); `~/` is the
    /// account's home. None: `~/Documents/Clips`.
    pub clips_folder: Option<String>,
}

impl Default for BrowserPrefs {
    fn default() -> Self {
        Self {
            agent_access: AgentAccessMode::Auto,
            agent_strip: false,
            persistent_agent_profile: true,
            block_trackers: true,
            extensions: Vec::new(),
            clips_folder: None,
        }
    }
}

/// Parses `"browser"` from a `settings.json` string; missing or invalid fields fall back to defaults.
pub fn parse(text: &str) -> BrowserPrefs {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(text) else {
        return BrowserPrefs::default();
    };
    let Some(section) = val.get("browser") else {
        return BrowserPrefs::default();
    };
    serde_json::from_value(section.clone()).unwrap_or_default()
}

/// Reads the current fork browser preferences from `settings.json`.
pub fn get() -> BrowserPrefs {
    std::fs::read_to_string(crate::settings::path())
        .map(|text| parse(&text))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_favor_low_friction_and_privacy() {
        let p = parse("{}");
        assert_eq!(p.agent_access, AgentAccessMode::Auto);
        assert!(!p.agent_strip);
        assert!(p.persistent_agent_profile);
        assert!(p.block_trackers);
        assert!(p.extensions.is_empty());
        assert_eq!(p.clips_folder, None);
        assert_eq!(parse(r#"{ "browser": { "clips_folder": "~/Vault/Clips" } }"#).clips_folder.as_deref(), Some("~/Vault/Clips"));
    }

    #[test]
    fn parses_extensions_list_with_optional_native_origin() {
        let p = parse(
            r#"{
                "browser": {
                    "extensions": [
                        { "path": "/opt/extensions/onepassword", "native_origin": "chrome-extension://aeblfdkhhhdcdjpifhhbdiojplfjncoa/" },
                        { "path": "/opt/extensions/reader" }
                    ]
                }
            }"#,
        );
        assert_eq!(
            p.extensions,
            vec![
                ExtensionEntry {
                    path: "/opt/extensions/onepassword".to_owned(),
                    native_origin: Some("chrome-extension://aeblfdkhhhdcdjpifhhbdiojplfjncoa/".to_owned()),
                },
                ExtensionEntry {
                    path: "/opt/extensions/reader".to_owned(),
                    native_origin: None,
                },
            ]
        );
    }

    #[test]
    fn partial_browser_section_overrides_only_named_fields() {
        let p = parse(r#"{ "browser": { "agent_access": "confirm", "agent_strip": true } }"#);
        assert_eq!(p.agent_access, AgentAccessMode::Confirm);
        assert!(p.agent_strip);
        assert!(p.persistent_agent_profile);
        assert!(p.block_trackers);

        let click = parse(r#"{ "browser": { "agent_access": "click", "block_trackers": false } }"#);
        assert_eq!(click.agent_access, AgentAccessMode::Click);
        assert!(!click.block_trackers);
    }

    #[test]
    fn invalid_json_or_unknown_mode_falls_back_to_defaults() {
        assert_eq!(parse("not json"), BrowserPrefs::default());
        assert_eq!(parse(r#"{ "browser": { "agent_access": "bogus" } }"#), BrowserPrefs::default());
    }
}
