//! FORK(browser): WebKit privacy constants — isolated persistent agent store ID
//! and native `WKContentRuleList` rules blocking third-party trackers/beacons.

#![cfg_attr(not(all(target_os = "macos", feature = "browser-webkit")), allow(dead_code))]

/// Deterministic UUID for Herdr's persistent agent-profile `WKWebsiteDataStore`
/// (`WKWebsiteDataStore.dataStoreForIdentifier:`, macOS 14+). Keeps agent
/// cookies and logins separate from the person's default WebKit store while
/// surviving app restarts.
pub const AGENT_STORE_UUID: &str = "9B8E3C72-6A41-4D5E-A1F0-3C7B2E8D4F1A";

/// Identifier under which the compiled tracker-blocking rule list is cached in
/// `WKContentRuleListStore`. Bump the suffix when changing `TRACKER_RULES_JSON`.
pub const TRACKER_RULES_ID: &str = "herdr-fork-trackers-v1";

/// Lean WebKit Content Blocker rule list blocking common third-party tracking,
/// ad, and session-replay beacons. Every rule is scoped to `"third-party"` so
/// visiting any domain directly still works.
pub const TRACKER_RULES_JSON: &str = r#"[
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?doubleclick\\.net/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?googlesyndication\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?googleadservices\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?google-analytics\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?googletagmanager\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://connect\\.facebook\\.net/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?facebook\\.com/tr(\\?|$|/)", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://bat\\.bing\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://(ads-twitter|analytics\\.twitter|static\\.ads-twitter)\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?clarity\\.ms/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?hotjar\\.(com|io)/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?fullstory\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://(api|cdn)\\.segment\\.(io|com)/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?mixpanel\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?amplitude\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?heapanalytics\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?scorecardresearch\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?quantserve\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?criteo\\.(com|net)/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?taboola\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://([^/]+\\.)?outbrain\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } },
  { "trigger": { "url-filter": "^https?://analytics\\.tiktok\\.com/", "load-type": ["third-party"] }, "action": { "type": "block" } }
]"#;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn tracker_rules_are_valid_third_party_webkit_content_blocker_rules() {
        let rules: Vec<Value> = serde_json::from_str(TRACKER_RULES_JSON).expect("valid JSON array");
        assert!(!rules.is_empty());
        for rule in &rules {
            let filter = rule["trigger"]["url-filter"].as_str().expect("url-filter string");
            assert!(filter.starts_with('^'), "rule filter should be anchored: {filter}");
            let load_type = rule["trigger"]["load-type"].as_array().expect("load-type array");
            assert_eq!(load_type, &[Value::String("third-party".into())], "rule must stay third-party only: {filter}");
            assert_eq!(rule["action"]["type"].as_str(), Some("block"));
        }
    }

    #[test]
    fn agent_store_uuid_is_canonical_rfc4122() {
        let parts: Vec<&str> = AGENT_STORE_UUID.split('-').collect();
        assert_eq!(parts.iter().map(|p| p.len()).collect::<Vec<_>>(), [8, 4, 4, 4, 12]);
        assert!(parts.iter().all(|p| p.chars().all(|c| c.is_ascii_hexdigit())));
    }
}
