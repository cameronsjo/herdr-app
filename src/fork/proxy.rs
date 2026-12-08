//! FORK(proxy): the macOS system proxy for the updater's curl calls.
//!
//! `/usr/bin/curl` reads proxy environment variables but not the system proxy
//! settings (System Settings > Network > Proxies), so on a network that only
//! routes out through a proxy the update check fails: the release host does
//! not resolve, or the proxy answers 407. `curl_args` resolves the proxy the
//! system would use for a URL and returns the flags that send curl through it,
//! authenticating with the login's Kerberos ticket (`--proxy-negotiate -U :`).
//! With no proxy for the URL it returns nothing, so curl behaves as before.
//!
//! Order: proxy environment variables set (curl uses them; nothing added),
//! then a PAC file (`ProxyAutoConfigURLString`, evaluated by CFNetwork, as
//! Safari does), then the static HTTPS proxy and its exception list.
//! Auto-discovery (WPAD) is not resolved.

/// The proxy settings `scutil --proxy` prints that the updater uses.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SystemProxy {
    pub pac: Option<String>,
    pub https: Option<(String, u16)>,
    pub exceptions: Vec<String>,
    pub exclude_simple: bool,
}

/// How a URL is reached.
#[derive(Debug, PartialEq, Eq)]
pub enum Route {
    Direct,
    /// Through `host:port`.
    Proxy(String),
    /// Ask the PAC file at this URL.
    Pac(String),
}

/// Reads `scutil --proxy` output. Keys it does not use are skipped; a key
/// that is switched off (`HTTPSEnable : 0`) leaves its proxy unset.
pub fn parse_scutil(text: &str) -> SystemProxy {
    let mut keys = std::collections::HashMap::new();
    let mut exceptions = Vec::new();
    let mut in_exceptions = false;
    for line in text.lines().map(str::trim) {
        if in_exceptions {
            if line == "}" {
                in_exceptions = false;
            } else if let Some((_, value)) = line.split_once(" : ") {
                exceptions.push(value.trim().to_owned());
            }
            continue;
        }
        let Some((key, value)) = line.split_once(" : ") else {
            continue;
        };
        if key == "ExceptionsList" {
            in_exceptions = value.trim() == "<array> {";
            continue;
        }
        keys.insert(key.to_owned(), value.trim().to_owned());
    }
    let on = |k: &str| keys.get(k).map(String::as_str) == Some("1");
    let pac = on("ProxyAutoConfigEnable")
        .then(|| keys.get("ProxyAutoConfigURLString").cloned())
        .flatten()
        .filter(|u| !u.is_empty());
    let https = on("HTTPSEnable")
        .then(|| {
            let host = keys.get("HTTPSProxy")?;
            let port = keys
                .get("HTTPSPort")
                .map_or(Some(443), |p| p.parse().ok())?;
            valid_endpoint(host, port).then(|| (host.clone(), port))
        })
        .flatten();
    SystemProxy {
        pac,
        https,
        exceptions,
        exclude_simple: on("ExcludeSimpleHostnames"),
    }
}

/// The host of an `http(s)://` URL, lowercased, without port or brackets.
pub fn host_of(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = if let Some(v6) = authority.strip_prefix('[') {
        v6.split(']').next()?
    } else {
        authority.split(':').next()?
    };
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// Whether `host` matches one entry of the exception list: an exact name, a
/// `*` wildcard (`*.local`), or an IPv4 prefix (`169.254/16`, `10.0.0.0/8`).
pub fn excepted(host: &str, entry: &str) -> bool {
    let entry = entry.trim().to_ascii_lowercase();
    if let Some((net, bits)) = entry.split_once('/') {
        return ipv4_in(host, net, bits);
    }
    if entry.contains('*') {
        glob(&entry, host)
    } else {
        entry == host
    }
}

fn glob(pattern: &str, text: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == text,
        Some((head, tail)) => {
            let Some(rest) = text.strip_prefix(head) else {
                return false;
            };
            (0..=rest.len())
                .filter(|&i| rest.is_char_boundary(i))
                .any(|i| glob(tail, &rest[i..]))
        }
    }
}

fn ipv4_in(host: &str, net: &str, bits: &str) -> bool {
    let Ok(addr) = host.parse::<std::net::Ipv4Addr>() else {
        return false;
    };
    let Ok(bits) = bits.parse::<u32>() else {
        return false;
    };
    if bits > 32 {
        return false;
    }
    // scutil writes short forms: `169.254/16` is 169.254.0.0/16.
    let mut octets = [0u8; 4];
    for (i, part) in net.split('.').enumerate() {
        let (Some(slot), Ok(v)) = (octets.get_mut(i), part.parse::<u8>()) else {
            return false;
        };
        *slot = v;
    }
    let mask = if bits == 0 {
        0
    } else {
        u32::MAX << (32 - bits)
    };
    u32::from(addr) & mask == u32::from(std::net::Ipv4Addr::from(octets)) & mask
}

/// Where the system sends a request for `host`.
pub fn route(proxy: &SystemProxy, host: &str) -> Route {
    if let Some(pac) = &proxy.pac {
        return Route::Pac(pac.clone());
    }
    let Some((p_host, port)) = &proxy.https else {
        return Route::Direct;
    };
    let simple = !host.contains('.') && !host.contains(':');
    if (proxy.exclude_simple && simple) || proxy.exceptions.iter().any(|e| excepted(host, e)) {
        return Route::Direct;
    }
    Route::Proxy(endpoint(p_host, *port))
}

/// The first usable answer of a PAC evaluation (CFNetwork's proxy list as
/// JSON): `Some(host:port)` for an HTTP or HTTPS proxy, `None` for DIRECT.
/// Kinds curl is not given here (SOCKS) are skipped, as a browser falls
/// through a PAC list; a list with nothing usable is DIRECT.
pub fn pac_choice(json: &str) -> Option<String> {
    let list: Vec<serde_json::Value> = serde_json::from_str(json).ok()?;
    for entry in list {
        match entry["kCFProxyTypeKey"].as_str() {
            Some("kCFProxyTypeNone") => return None,
            Some("kCFProxyTypeHTTP" | "kCFProxyTypeHTTPS") => {
                let host = entry["kCFProxyHostNameKey"].as_str().unwrap_or_default();
                let port = entry["kCFProxyPortNumberKey"]
                    .as_u64()
                    .and_then(|p| u16::try_from(p).ok())
                    .unwrap_or(0);
                if valid_endpoint(host, port) {
                    return Some(endpoint(host, port));
                }
            }
            _ => {}
        }
    }
    None
}

/// A host name or IP literal and a non-zero port: what goes into `-x`.
fn valid_endpoint(host: &str, port: u16) -> bool {
    port != 0
        && !host.is_empty()
        && host.len() <= 253
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
}

fn endpoint(host: &str, port: u16) -> String {
    if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

/// curl's flags for a proxy that may ask for Negotiate (Kerberos/SPNEGO)
/// authentication; `-U :` takes the identity from the login's ticket.
pub fn proxy_flags(endpoint: &str) -> Vec<String> {
    vec![
        "-x".into(),
        format!("http://{endpoint}"),
        "--proxy-negotiate".into(),
        "-U".into(),
        ":".into(),
    ]
}

/// Whether the environment already gives curl a proxy for `url`.
pub fn env_has_proxy(url: &str, get: impl Fn(&str) -> Option<String>) -> bool {
    let https = url.starts_with("https://");
    // curl reads only the lowercase http_proxy (CGI's HTTP_PROXY is a header).
    let names: &[&str] = if https {
        &["https_proxy", "HTTPS_PROXY", "all_proxy", "ALL_PROXY"]
    } else {
        &["http_proxy", "all_proxy", "ALL_PROXY"]
    };
    names.iter().any(|n| get(n).is_some_and(|v| !v.is_empty()))
}

/// The proxy flags for one curl call to `url`: empty for a direct request.
/// Any failure (no scutil, a PAC that will not load) is logged and leaves
/// the request direct, as it was before this module.
#[cfg(target_os = "macos")]
pub fn curl_args(url: &str) -> Vec<String> {
    if env_has_proxy(url, |n| std::env::var(n).ok()) {
        return Vec::new();
    }
    let Some(host) = host_of(url) else {
        return Vec::new();
    };
    let scutil = match std::process::Command::new("/usr/sbin/scutil")
        .arg("--proxy")
        .stdin(std::process::Stdio::null())
        .output()
    {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).into_owned(),
        Ok(out) => {
            tracing::warn!(
                "Reading the system proxy failed; requesting directly. scutil: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            );
            return Vec::new();
        }
        Err(e) => {
            tracing::warn!("Reading the system proxy failed; requesting directly. scutil: {e}");
            return Vec::new();
        }
    };
    let chosen = match route(&parse_scutil(&scutil), &host) {
        Route::Direct => None,
        Route::Proxy(p) => Some(p),
        Route::Pac(pac_url) => match pac_text(&pac_url).and_then(|script| pac_eval(&script, url)) {
            Ok(choice) => choice,
            Err(e) => {
                tracing::warn!(
                    "Evaluating the proxy auto-config failed; requesting directly. PAC: {pac_url}, Error: {e}"
                );
                None
            }
        },
    };
    chosen.map(|p| proxy_flags(&p)).unwrap_or_default()
}

#[cfg(not(target_os = "macos"))]
pub fn curl_args(_url: &str) -> Vec<String> {
    Vec::new()
}

/// A PAC file larger than this is not evaluated (it goes in as an argument).
#[cfg(target_os = "macos")]
const PAC_MAX: usize = 512 * 1024;

/// The PAC file, fetched directly: it is how the proxy is found, so it is
/// normally served from inside the network.
#[cfg(target_os = "macos")]
fn pac_text(pac_url: &str) -> Result<String, String> {
    let out = crate::spawn::command(crate::update::system("curl"))
        .args([
            "-fsSL",
            "--noproxy",
            "*",
            "--max-time",
            "10",
            "--max-filesize",
            &PAC_MAX.to_string(),
            pac_url,
        ])
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "curl: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    String::from_utf8(out.stdout).map_err(|e| format!("not UTF-8: {e}"))
}

/// CFNetwork evaluates the script for the URL (the same evaluator the system
/// uses, with the PAC helper functions), called through JavaScript for
/// Automation so the app needs no CFNetwork binding.
#[cfg(target_os = "macos")]
const PAC_EVAL: &str = "ObjC.import('Foundation'); ObjC.import('CoreServices');
function run(argv) {
  const res = $.CFNetworkCopyProxiesForAutoConfigurationScript($(argv[0]), $.NSURL.URLWithString(argv[1]), null);
  return JSON.stringify(ObjC.deepUnwrap(ObjC.castRefToObject(res)) || null);
}";

/// `Ok(Some(host:port))` to use a proxy, `Ok(None)` for DIRECT.
#[cfg(target_os = "macos")]
pub fn pac_eval(script: &str, url: &str) -> Result<Option<String>, String> {
    let out = std::process::Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", "-e", PAC_EVAL, script, url])
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("osascript: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() || text.trim() == "null" {
        return Err(format!(
            "the PAC script gave no answer: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(pac_choice(text.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAC: &str = include_str!("fixtures/scutil-pac.txt");
    const STATIC: &str = include_str!("fixtures/scutil-static.txt");
    const DIRECT: &str = include_str!("fixtures/scutil-direct.txt");
    const PAC_RESULT: &str = include_str!("fixtures/pac-result.json");

    #[test]
    fn scutil_output_parses_into_pac_static_and_none() {
        let pac = parse_scutil(PAC);
        assert_eq!(pac.pac.as_deref(), Some("http://pac.example/proxy.pac"));
        assert_eq!(pac.https, None);
        let fixed = parse_scutil(STATIC);
        assert_eq!(fixed.pac, None);
        assert_eq!(fixed.https, Some(("proxy.example".into(), 8080)));
        assert_eq!(
            fixed.exceptions,
            [
                "*.local",
                "169.254/16",
                "intranet.example",
                "*.corp.example",
                "10.0/8"
            ]
        );
        assert!(fixed.exclude_simple);
        assert_eq!(
            parse_scutil(DIRECT),
            SystemProxy {
                exceptions: vec!["*.local".into(), "169.254/16".into()],
                ..Default::default()
            }
        );
    }

    #[test]
    fn a_proxy_switched_off_or_malformed_is_not_used() {
        let off = STATIC
            .replace("HTTPSEnable : 1", "HTTPSEnable : 0")
            .replace("ProxyAutoConfigEnable : 1", "");
        assert_eq!(parse_scutil(&off).https, None);
        let bad_port = STATIC.replace("HTTPSPort : 8080", "HTTPSPort : 99999");
        assert_eq!(parse_scutil(&bad_port).https, None);
        let bad_host = STATIC.replace(
            "HTTPSProxy : proxy.example",
            "HTTPSProxy : proxy.example;rm",
        );
        assert_eq!(parse_scutil(&bad_host).https, None);
        let pac_off = PAC.replace("ProxyAutoConfigEnable : 1", "ProxyAutoConfigEnable : 0");
        assert_eq!(parse_scutil(&pac_off).pac, None);
    }

    #[test]
    fn static_proxy_routes_the_release_host_and_honours_exceptions() {
        let p = parse_scutil(STATIC);
        assert_eq!(
            route(&p, "releases.example.dev"),
            Route::Proxy("proxy.example:8080".into())
        );
        for host in [
            "printer.local",
            "intranet.example",
            "build.corp.example",
            "169.254.3.4",
            "10.20.30.40",
            "intranet",
        ] {
            assert_eq!(route(&p, host), Route::Direct, "{host}");
        }
        assert_eq!(
            route(&p, "11.0.0.1"),
            Route::Proxy("proxy.example:8080".into())
        );
        assert_eq!(
            route(&parse_scutil(DIRECT), "releases.example.dev"),
            Route::Direct
        );
        assert_eq!(
            route(&parse_scutil(PAC), "releases.example.dev"),
            Route::Pac("http://pac.example/proxy.pac".into())
        );
    }

    #[test]
    fn pac_answers_pick_the_first_http_proxy_or_direct() {
        assert_eq!(
            pac_choice(PAC_RESULT).as_deref(),
            Some("proxy.example:8080")
        );
        assert_eq!(
            pac_choice(
                r#"[{"kCFProxyTypeKey":"kCFProxyTypeNone"},{"kCFProxyTypeKey":"kCFProxyTypeHTTP","kCFProxyHostNameKey":"proxy.example","kCFProxyPortNumberKey":8080}]"#
            ),
            None
        );
        assert_eq!(
            pac_choice(
                r#"[{"kCFProxyTypeKey":"kCFProxyTypeSOCKS","kCFProxyHostNameKey":"socks.example","kCFProxyPortNumberKey":1080}]"#
            ),
            None
        );
        assert_eq!(
            pac_choice(
                r#"[{"kCFProxyTypeKey":"kCFProxyTypeHTTP","kCFProxyHostNameKey":"-o/etc/x","kCFProxyPortNumberKey":8080}]"#
            ),
            None
        );
        assert_eq!(pac_choice("not json"), None);
    }

    #[test]
    fn flags_send_curl_through_the_proxy_with_negotiate() {
        assert_eq!(
            proxy_flags("proxy.example:8080"),
            [
                "-x",
                "http://proxy.example:8080",
                "--proxy-negotiate",
                "-U",
                ":"
            ]
        );
        assert_eq!(endpoint("fd00::1", 8080), "[fd00::1]:8080");
    }

    #[test]
    fn hosts_come_out_of_urls() {
        assert_eq!(
            host_of("https://Releases.Example.dev/core/latest.json").as_deref(),
            Some("releases.example.dev")
        );
        assert_eq!(
            host_of("https://user@releases.example.dev:8443/x").as_deref(),
            Some("releases.example.dev")
        );
        assert_eq!(host_of("http://[fd00::1]:80/").as_deref(), Some("fd00::1"));
        assert_eq!(host_of("no-scheme"), None);
    }

    #[test]
    fn a_proxy_in_the_environment_wins() {
        let env = |set: &'static [(&'static str, &'static str)]| {
            move |n: &str| {
                set.iter()
                    .find(|(k, _)| *k == n)
                    .map(|(_, v)| (*v).to_owned())
            }
        };
        assert!(env_has_proxy(
            "https://h/",
            env(&[("HTTPS_PROXY", "http://proxy.example:8080")])
        ));
        assert!(env_has_proxy(
            "https://h/",
            env(&[("all_proxy", "http://proxy.example:8080")])
        ));
        assert!(!env_has_proxy("https://h/", env(&[("HTTPS_PROXY", "")])));
        assert!(!env_has_proxy(
            "https://h/",
            env(&[("http_proxy", "http://proxy.example:8080")])
        ));
        assert!(!env_has_proxy(
            "http://h/",
            env(&[("HTTP_PROXY", "http://proxy.example:8080")])
        ));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn cfnetwork_evaluates_a_pac_script() {
        let script = r#"function FindProxyForURL(url, host) { if (dnsDomainIs(host, ".example.dev")) return "PROXY proxy.example:8080; DIRECT"; return "DIRECT"; }"#;
        assert_eq!(
            pac_eval(script, "https://releases.example.dev/core/latest.json")
                .unwrap()
                .as_deref(),
            Some("proxy.example:8080")
        );
        assert_eq!(
            pac_eval(script, "https://elsewhere.example.org/").unwrap(),
            None
        );
        assert!(pac_eval("function FindProxyForURL(", "https://releases.example.dev/").is_err());
    }
}
