//! Automatic and manual proxy resolution for the in-app updater.
//!
//! Resolution order:
//! 1. Explicit manual proxy URL from user settings (`AppSettings::proxy_url`).
//! 2. Standard proxy environment variables (`HTTPS_PROXY`, `ALL_PROXY`, `HTTP_PROXY`,
//!    respecting `NO_PROXY`).
//! 3. OS system proxy configuration (on Windows, full WinHTTP resolution including
//!    PAC scripts, WPAD auto-discovery, per-protocol `ProxyServer` strings, bypass
//!    lists, and `netsh winhttp` defaults).
//!
//! When this module returns `None`, `tauri-plugin-updater` falls back to `reqwest`'s
//! built-in `system-proxy` handling (e.g. macOS `SCDynamicStore` or direct connection).

/// Default release manifest endpoint checked by `tauri-plugin-updater`.
pub const UPDATE_CHECK_URL: &str =
    "https://github.com/jerry-leem/tokentray/releases/latest/download/latest.json";

/// Normalizes a user-supplied or OS-supplied proxy address into a URL accepted
/// by `reqwest::Proxy`.
///
/// Bare `host:port` values default to the `http://` scheme.
pub fn normalize_proxy_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.contains("://") {
        Some(trimmed.to_string())
    } else {
        Some(format!("http://{trimmed}"))
    }
}

/// Extracts `(scheme, host)` from a URL string without external crates.
fn extract_scheme_and_host(url: &str) -> (Option<&str>, Option<&str>) {
    let trimmed = url.trim();
    let (scheme, rest) = match trimmed.split_once("://") {
        Some((s, r)) => (Some(s), r),
        None => (None, trimmed),
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, hp)| hp)
        .unwrap_or(authority);
    let host = if let Some(bracketed) = host_port.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    let host = if host.is_empty() { None } else { Some(host) };
    (scheme, host)
}

/// Returns `true` if `host` matches any entry in a semicolon- or comma-separated
/// bypass list (`NO_PROXY` or Windows `ProxyOverride` / `lpszProxyBypass`).
pub fn is_host_bypassed(host: &str, bypass_list: &str) -> bool {
    let host_lower = host.trim().to_ascii_lowercase();
    if host_lower.is_empty() {
        return false;
    }

    for raw_entry in bypass_list.split([';', ',']) {
        let entry = raw_entry.trim();
        if entry.is_empty() {
            continue;
        }
        if entry == "*" {
            return true;
        }
        if entry.eq_ignore_ascii_case("<local>") {
            if !host_lower.contains('.') || host_lower == "localhost" {
                return true;
            }
            continue;
        }

        // Strip optional leading wildcard (`*.example.com`) or dot (`.example.com`),
        // and ignore optional `:port` suffix.
        let pattern = entry
            .strip_prefix("*.")
            .or_else(|| entry.strip_prefix('.'))
            .unwrap_or(entry);
        let pattern = pattern.split(':').next().unwrap_or("").to_ascii_lowercase();
        if pattern.is_empty() {
            continue;
        }

        if host_lower == pattern || host_lower.ends_with(&format!(".{pattern}")) {
            return true;
        }
    }

    false
}

/// Parses Windows WinHTTP / Internet Settings proxy strings into a single proxy URL
/// suitable for `target_scheme` (`"https"` or `"http"`).
///
/// Supported formats:
/// - Single address: `"proxy.corp.local:8080"`, `"http://proxy.corp.local:8080"`
/// - Semicolon/whitespace-separated list: `"proxy1:8080;proxy2:8080"`
/// - Per-protocol mapping: `"http=p1:8080;https=p2:8443;socks=s:1080"`
/// - PAC-style directives: `"PROXY proxy1:8080; DIRECT"`, `"SOCKS5 proxy:1080"`
pub fn parse_windows_proxy_string(raw: &str, target_scheme: &str) -> Option<String> {
    let mut https_proxy: Option<String> = None;
    let mut http_proxy: Option<String> = None;
    let mut generic_proxy: Option<String> = None;
    let mut socks_proxy: Option<String> = None;

    for segment in raw.split(';') {
        let segment = segment.trim();
        if segment.is_empty() || segment.eq_ignore_ascii_case("DIRECT") {
            continue;
        }

        // Handle PAC-style keyword prefixes (e.g. `PROXY host:port`, `SOCKS5 host:port`).
        if let Some((directive, rest)) = segment.split_once(char::is_whitespace) {
            let directive_upper = directive.to_ascii_uppercase();
            let value = rest.split_whitespace().next().unwrap_or("").trim();
            if !value.is_empty() {
                match directive_upper.as_str() {
                    "PROXY" | "HTTP" => {
                        if generic_proxy.is_none() {
                            generic_proxy = normalize_proxy_url(value);
                        }
                        continue;
                    }
                    "HTTPS" => {
                        if https_proxy.is_none() {
                            https_proxy = Some(if value.contains("://") {
                                value.to_string()
                            } else {
                                format!("https://{value}")
                            });
                        }
                        continue;
                    }
                    "SOCKS" | "SOCKS5" => {
                        if socks_proxy.is_none() {
                            socks_proxy = Some(if value.contains("://") {
                                value.to_string()
                            } else {
                                format!("socks5h://{value}")
                            });
                        }
                        continue;
                    }
                    "SOCKS4" => {
                        if socks_proxy.is_none() {
                            socks_proxy = Some(if value.contains("://") {
                                value.to_string()
                            } else {
                                format!("socks4a://{value}")
                            });
                        }
                        continue;
                    }
                    _ => {}
                }
            }
        }

        // Handle Windows per-protocol syntax (`http=host:port;https=host:port;socks=host:port`).
        let scheme_sep = segment.find("://");
        let eq_pos = segment.find('=');
        if let Some(eq) = eq_pos {
            if scheme_sep.is_none_or(|sep| eq < sep) {
                let proto = segment[..eq].trim().to_ascii_lowercase();
                let value = segment[eq + 1..]
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim();
                if value.is_empty() {
                    continue;
                }
                match proto.as_str() {
                    "https" => {
                        if https_proxy.is_none() {
                            https_proxy = normalize_proxy_url(value);
                        }
                    }
                    "http" => {
                        if http_proxy.is_none() {
                            http_proxy = normalize_proxy_url(value);
                        }
                    }
                    "socks" | "socks5" | "socks5h" => {
                        if socks_proxy.is_none() {
                            socks_proxy = Some(if value.contains("://") {
                                value.to_string()
                            } else {
                                format!("socks5h://{value}")
                            });
                        }
                    }
                    "socks4" | "socks4a" => {
                        if socks_proxy.is_none() {
                            socks_proxy = Some(if value.contains("://") {
                                value.to_string()
                            } else {
                                format!("socks4a://{value}")
                            });
                        }
                    }
                    _ => {}
                }
                continue;
            }
        }

        // Plain host[:port] or full URL (possibly space-separated fallback list).
        if generic_proxy.is_none() {
            if let Some(first) = segment.split_whitespace().next() {
                generic_proxy = normalize_proxy_url(first);
            }
        }
    }

    if target_scheme.eq_ignore_ascii_case("https") {
        https_proxy.or(generic_proxy).or(http_proxy).or(socks_proxy)
    } else {
        http_proxy.or(generic_proxy).or(https_proxy).or(socks_proxy)
    }
}

/// Resolves a proxy from an environment lookup closure for `target_url`.
fn resolve_env_proxy_with<F>(target_url: &str, lookup: F) -> Option<String>
where
    F: Fn(&str) -> Option<String>,
{
    let (scheme, host) = extract_scheme_and_host(target_url);

    if let Some(host) = host {
        if let Some(no_proxy) = lookup("NO_PROXY").or_else(|| lookup("no_proxy")) {
            if is_host_bypassed(host, &no_proxy) {
                return None;
            }
        }
    }

    let is_https = scheme.unwrap_or("https").eq_ignore_ascii_case("https");
    let keys: &[&str] = if is_https {
        &[
            "HTTPS_PROXY",
            "https_proxy",
            "ALL_PROXY",
            "all_proxy",
            "HTTP_PROXY",
            "http_proxy",
        ]
    } else {
        &["HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"]
    };

    for key in keys {
        if let Some(val) = lookup(key) {
            if let Some(normalized) = normalize_proxy_url(&val) {
                return Some(normalized);
            }
        }
    }

    None
}

/// Resolves a proxy from process environment variables.
pub fn resolve_env_proxy(target_url: &str) -> Option<String> {
    resolve_env_proxy_with(target_url, |key| std::env::var(key).ok())
}

/// Resolves the effective proxy URL for the updater.
///
/// Priority:
/// 1. Explicit `manual_proxy` (from user settings)
/// 2. Environment variables (`HTTPS_PROXY`, `ALL_PROXY`, `HTTP_PROXY`, respecting `NO_PROXY`)
/// 3. OS system proxy (Windows WinHTTP PAC/WPAD/static/default)
pub fn resolve_update_proxy(manual_proxy: Option<&str>, target_url: &str) -> Option<String> {
    if let Some(manual) = manual_proxy.and_then(normalize_proxy_url) {
        return Some(manual);
    }

    if let Some(env_proxy) = resolve_env_proxy(target_url) {
        return Some(env_proxy);
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(win_proxy) = win::resolve_system_proxy(target_url) {
            return Some(win_proxy);
        }
    }

    None
}

#[cfg(target_os = "windows")]
mod win {
    use std::ffi::{c_void, OsStr};
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    use super::{extract_scheme_and_host, is_host_bypassed, parse_windows_proxy_string};

    const WINHTTP_ACCESS_TYPE_NO_PROXY: u32 = 1;
    const WINHTTP_ACCESS_TYPE_NAMED_PROXY: u32 = 3;
    const WINHTTP_AUTOPROXY_AUTO_DETECT: u32 = 0x0000_0001;
    const WINHTTP_AUTOPROXY_CONFIG_URL: u32 = 0x0000_0002;
    const WINHTTP_AUTO_DETECT_TYPE_DHCP: u32 = 0x0000_0001;
    const WINHTTP_AUTO_DETECT_TYPE_DNS_A: u32 = 0x0000_0002;

    #[repr(C)]
    struct WinHttpCurrentUserIeProxyConfig {
        f_auto_detect: i32,
        lpsz_auto_config_url: *mut u16,
        lpsz_proxy: *mut u16,
        lpsz_proxy_bypass: *mut u16,
    }

    #[repr(C)]
    struct WinHttpAutoProxyOptions {
        dw_flags: u32,
        dw_auto_detect_flags: u32,
        lpsz_auto_config_url: *const u16,
        lpv_reserved: *mut c_void,
        dw_reserved: u32,
        f_auto_logon_if_challenged: i32,
    }

    #[repr(C)]
    struct WinHttpProxyInfo {
        dw_access_type: u32,
        lpsz_proxy: *mut u16,
        lpsz_proxy_bypass: *mut u16,
    }

    #[link(name = "winhttp")]
    extern "system" {
        fn WinHttpOpen(
            psz_agent_w: *const u16,
            dw_access_type: u32,
            psz_proxy_w: *const u16,
            psz_proxy_bypass_w: *const u16,
            dw_flags: u32,
        ) -> *mut c_void;

        fn WinHttpCloseHandle(h_internet: *mut c_void) -> i32;

        fn WinHttpGetIEProxyConfigForCurrentUser(
            p_proxy_config: *mut WinHttpCurrentUserIeProxyConfig,
        ) -> i32;

        fn WinHttpGetProxyForUrl(
            h_session: *mut c_void,
            lpcwsz_url: *const u16,
            p_auto_proxy_options: *const WinHttpAutoProxyOptions,
            p_proxy_info: *mut WinHttpProxyInfo,
        ) -> i32;

        fn WinHttpGetDefaultProxyConfiguration(p_proxy_info: *mut WinHttpProxyInfo) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    unsafe fn wide_ptr_to_string(ptr: *const u16) -> Option<String> {
        if ptr.is_null() {
            return None;
        }
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        if len == 0 {
            return None;
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        Some(String::from_utf16_lossy(slice))
    }

    unsafe fn free_global(ptr: *mut u16) {
        if !ptr.is_null() {
            GlobalFree(ptr.cast::<c_void>());
        }
    }

    struct IeConfigGuard(WinHttpCurrentUserIeProxyConfig);
    impl Drop for IeConfigGuard {
        fn drop(&mut self) {
            unsafe {
                free_global(self.0.lpsz_auto_config_url);
                free_global(self.0.lpsz_proxy);
                free_global(self.0.lpsz_proxy_bypass);
            }
        }
    }

    struct ProxyInfoGuard(WinHttpProxyInfo);
    impl Drop for ProxyInfoGuard {
        fn drop(&mut self) {
            unsafe {
                free_global(self.0.lpsz_proxy);
                free_global(self.0.lpsz_proxy_bypass);
            }
        }
    }

    struct SessionGuard(*mut c_void);
    impl Drop for SessionGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    WinHttpCloseHandle(self.0);
                }
            }
        }
    }

    /// Queries `WinHttpGetProxyForUrl` with the given auto-proxy options.
    ///
    /// Returns:
    /// - `Some(Some(proxy_url))` when WinHTTP resolved a named proxy
    /// - `Some(None)` when WinHTTP explicitly resolved `DIRECT` (no proxy)
    /// - `None` when the WinHTTP call failed
    unsafe fn query_auto_proxy(
        session: *mut c_void,
        target_wide: &[u16],
        options: &WinHttpAutoProxyOptions,
        target_scheme: &str,
    ) -> Option<Option<String>> {
        let mut info = ProxyInfoGuard(WinHttpProxyInfo {
            dw_access_type: 0,
            lpsz_proxy: ptr::null_mut(),
            lpsz_proxy_bypass: ptr::null_mut(),
        });

        let ok = WinHttpGetProxyForUrl(session, target_wide.as_ptr(), options, &mut info.0);
        if ok == 0 {
            return None;
        }

        if info.0.dw_access_type == WINHTTP_ACCESS_TYPE_NAMED_PROXY {
            if let Some(raw) = wide_ptr_to_string(info.0.lpsz_proxy) {
                return Some(parse_windows_proxy_string(&raw, target_scheme));
            }
        }
        Some(None)
    }

    pub(super) fn resolve_system_proxy(target_url: &str) -> Option<String> {
        let (scheme, host) = extract_scheme_and_host(target_url);
        let target_scheme = scheme.unwrap_or("https");

        unsafe {
            let mut ie_config = IeConfigGuard(WinHttpCurrentUserIeProxyConfig {
                f_auto_detect: 0,
                lpsz_auto_config_url: ptr::null_mut(),
                lpsz_proxy: ptr::null_mut(),
                lpsz_proxy_bypass: ptr::null_mut(),
            });

            if WinHttpGetIEProxyConfigForCurrentUser(&mut ie_config.0) != 0 {
                let has_pac = !ie_config.0.lpsz_auto_config_url.is_null()
                    && *ie_config.0.lpsz_auto_config_url != 0;
                let has_wpad = ie_config.0.f_auto_detect != 0;

                if has_pac || has_wpad {
                    let agent = to_wide_null("TokenTray-Updater/1.0");
                    let session = SessionGuard(WinHttpOpen(
                        agent.as_ptr(),
                        WINHTTP_ACCESS_TYPE_NO_PROXY,
                        ptr::null(),
                        ptr::null(),
                        0,
                    ));

                    if !session.0.is_null() {
                        let target_wide = to_wide_null(target_url);

                        // 1. Explicit PAC URL first (avoids slow WPAD timeout when PAC is set).
                        if has_pac {
                            let options = WinHttpAutoProxyOptions {
                                dw_flags: WINHTTP_AUTOPROXY_CONFIG_URL,
                                dw_auto_detect_flags: 0,
                                lpsz_auto_config_url: ie_config.0.lpsz_auto_config_url,
                                lpv_reserved: ptr::null_mut(),
                                dw_reserved: 0,
                                f_auto_logon_if_challenged: 1,
                            };
                            if let Some(resolved) =
                                query_auto_proxy(session.0, &target_wide, &options, target_scheme)
                            {
                                return resolved;
                            }
                        }

                        // 2. WPAD auto-discovery (DHCP + DNS).
                        if has_wpad {
                            let options = WinHttpAutoProxyOptions {
                                dw_flags: WINHTTP_AUTOPROXY_AUTO_DETECT,
                                dw_auto_detect_flags: WINHTTP_AUTO_DETECT_TYPE_DHCP
                                    | WINHTTP_AUTO_DETECT_TYPE_DNS_A,
                                lpsz_auto_config_url: ptr::null(),
                                lpv_reserved: ptr::null_mut(),
                                dw_reserved: 0,
                                f_auto_logon_if_challenged: 1,
                            };
                            if let Some(Some(proxy)) =
                                query_auto_proxy(session.0, &target_wide, &options, target_scheme)
                            {
                                return Some(proxy);
                            }
                        }
                    }
                }

                // 3. Manual static IE/Windows proxy settings (respecting bypass list).
                if let Some(raw_proxy) = wide_ptr_to_string(ie_config.0.lpsz_proxy) {
                    let bypassed = host
                        .zip(wide_ptr_to_string(ie_config.0.lpsz_proxy_bypass))
                        .is_some_and(|(h, bypass)| is_host_bypassed(h, &bypass));
                    if bypassed {
                        return None;
                    }
                    if let Some(parsed) = parse_windows_proxy_string(&raw_proxy, target_scheme) {
                        return Some(parsed);
                    }
                }
            }

            // 4. Fallback to machine-wide `netsh winhttp` proxy configuration.
            let mut default_info = ProxyInfoGuard(WinHttpProxyInfo {
                dw_access_type: 0,
                lpsz_proxy: ptr::null_mut(),
                lpsz_proxy_bypass: ptr::null_mut(),
            });
            if WinHttpGetDefaultProxyConfiguration(&mut default_info.0) != 0
                && default_info.0.dw_access_type == WINHTTP_ACCESS_TYPE_NAMED_PROXY
            {
                if let Some(raw_proxy) = wide_ptr_to_string(default_info.0.lpsz_proxy) {
                    let bypassed = host
                        .zip(wide_ptr_to_string(default_info.0.lpsz_proxy_bypass))
                        .is_some_and(|(h, bypass)| is_host_bypassed(h, &bypass));
                    if !bypassed {
                        return parse_windows_proxy_string(&raw_proxy, target_scheme);
                    }
                }
            }
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn normalize_proxy_url_handles_schemes_and_blank() {
        assert_eq!(normalize_proxy_url(""), None);
        assert_eq!(normalize_proxy_url("   \t\n "), None);
        assert_eq!(
            normalize_proxy_url("proxy.corp.local:8080"),
            Some("http://proxy.corp.local:8080".to_string())
        );
        assert_eq!(
            normalize_proxy_url("  http://user:pass@10.0.0.1:3128  "),
            Some("http://user:pass@10.0.0.1:3128".to_string())
        );
        assert_eq!(
            normalize_proxy_url("socks5h://127.0.0.1:1080"),
            Some("socks5h://127.0.0.1:1080".to_string())
        );
    }

    #[test]
    fn parse_windows_proxy_single_and_list() {
        assert_eq!(
            parse_windows_proxy_string("10.0.0.1:8080", "https"),
            Some("http://10.0.0.1:8080".to_string())
        );
        assert_eq!(
            parse_windows_proxy_string("proxy1.corp:8080;proxy2.corp:8080", "https"),
            Some("http://proxy1.corp:8080".to_string())
        );
        assert_eq!(
            parse_windows_proxy_string("proxy1.corp:8080 proxy2.corp:8080", "https"),
            Some("http://proxy1.corp:8080".to_string())
        );
    }

    #[test]
    fn parse_windows_proxy_per_protocol() {
        let raw = "http=http-proxy.corp:8080;https=https-proxy.corp:8443;socks=socks.corp:1080";
        assert_eq!(
            parse_windows_proxy_string(raw, "https"),
            Some("http://https-proxy.corp:8443".to_string())
        );
        assert_eq!(
            parse_windows_proxy_string(raw, "http"),
            Some("http://http-proxy.corp:8080".to_string())
        );

        // Falls back to http= when https= is absent (HTTP CONNECT proxy).
        assert_eq!(
            parse_windows_proxy_string("http=only-http.corp:8080", "https"),
            Some("http://only-http.corp:8080".to_string())
        );

        // Falls back to socks= when neither https= nor http= is present.
        assert_eq!(
            parse_windows_proxy_string("socks=127.0.0.1:1080", "https"),
            Some("socks5h://127.0.0.1:1080".to_string())
        );
    }

    #[test]
    fn parse_windows_proxy_pac_directives() {
        assert_eq!(
            parse_windows_proxy_string("PROXY pac-proxy.corp:8080; DIRECT", "https"),
            Some("http://pac-proxy.corp:8080".to_string())
        );
        assert_eq!(
            parse_windows_proxy_string("SOCKS5 127.0.0.1:1080; DIRECT", "https"),
            Some("socks5h://127.0.0.1:1080".to_string())
        );
        assert_eq!(parse_windows_proxy_string("DIRECT", "https"), None);
    }

    #[test]
    fn bypass_list_matching() {
        let bypass = "localhost;127.0.0.1;*.corp.local;.internal.net;<local>";
        assert!(is_host_bypassed("localhost", bypass));
        assert!(is_host_bypassed("127.0.0.1", bypass));
        assert!(is_host_bypassed("git.corp.local", bypass));
        assert!(is_host_bypassed("corp.local", bypass));
        assert!(is_host_bypassed("api.internal.net", bypass));
        assert!(is_host_bypassed("intranet", bypass));
        assert!(!is_host_bypassed("github.com", bypass));
        assert!(!is_host_bypassed("notcorp.local", bypass));
        assert!(is_host_bypassed("github.com", "*"));
    }

    #[test]
    fn env_proxy_resolution_and_no_proxy() {
        let mut env = HashMap::new();
        env.insert("HTTPS_PROXY", "proxy.corp:8080");
        assert_eq!(
            resolve_env_proxy_with(UPDATE_CHECK_URL, |k| env.get(k).map(|v| (*v).to_string())),
            Some("http://proxy.corp:8080".to_string())
        );

        env.insert("NO_PROXY", "github.com,*.local");
        assert_eq!(
            resolve_env_proxy_with(UPDATE_CHECK_URL, |k| env.get(k).map(|v| (*v).to_string())),
            None
        );
    }

    #[test]
    fn manual_proxy_takes_priority() {
        assert_eq!(
            resolve_update_proxy(Some("10.1.2.3:3128"), UPDATE_CHECK_URL),
            Some("http://10.1.2.3:3128".to_string())
        );
    }
}
