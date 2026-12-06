use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::process::Command;
use std::time::Duration;

pub use crate::contract_generated::ProxyState;

/// Port scan candidates in priority order (most common first).
const CANDIDATES: &[(&str, u16, &str)] = &[
    ("127.0.0.1", 7890, "http"),   // Clash Verge / ClashX
    ("127.0.0.1", 10808, "http"),  // V2Ray HTTP
    ("127.0.0.1", 1080, "socks5"), // V2Ray SOCKS5 / Shadowrocket
    ("127.0.0.1", 7891, "socks5"), // Clash SOCKS5
    ("127.0.0.1", 6152, "http"),   // Surge
    ("127.0.0.1", 10809, "http"),  // V2RayN
    ("127.0.0.1", 8388, "socks5"), // Shadowsocks
    ("127.0.0.1", 1086, "socks5"), // V2Ray SOCKS5 alt
];

const TCP_TIMEOUT_MS: u64 = 1_000;
const VERIFY_TIMEOUT_SECS: u64 = 5;

fn proxy_none() -> ProxyState {
    ProxyState {
        proxy_url: None,
        proxy_type: None,
        port: None,
        verified: false,
        method: None,
    }
}

/// Main entry point. Scans local ports + system proxy settings, verifies
/// the first working HTTP proxy, and returns the result.
pub fn detect_proxy() -> ProxyState {
    detect_proxy_inner(None)
}

/// Entry point with app_config awareness. Reads proxy_mode (auto/manual/direct)
/// from app_config and applies user preference.
#[allow(dead_code)]
pub fn detect_proxy_with_config(data_dir: &std::path::Path) -> ProxyState {
    let mode = crate::db::get_config(data_dir, "proxy_mode").ok().flatten();
    if let Some(ref mode) = mode {
        if mode == "direct" {
            return ProxyState {
                proxy_url: None,
                proxy_type: None,
                port: None,
                verified: false,
                method: Some("direct".into()),
            };
        }
        if mode == "manual" {
            if let Ok(Some(url)) = crate::db::get_config(data_dir, "proxy_override") {
                if !url.is_empty() {
                    let proxy_type = if url.contains("socks5") {
                        "socks5"
                    } else {
                        "http"
                    };
                    return ProxyState {
                        proxy_url: Some(url),
                        proxy_type: Some(proxy_type.into()),
                        port: None,
                        verified: true,
                        method: Some("manual".into()),
                    };
                }
            }
        }
    }
    detect_proxy_inner(None)
}

fn detect_proxy_inner(_data_dir: Option<&std::path::Path>) -> ProxyState {
    // 1. Check macOS system proxy settings
    if let Some((host, port)) = detect_system_proxy() {
        if verify_http_proxy(&host, port) {
            return ProxyState {
                proxy_url: Some(format!("http://{}:{}", host, port)),
                proxy_type: Some("http".into()),
                port: Some(i64::from(port)),
                verified: true,
                method: Some("system_proxy".into()),
            };
        }
    }

    // 2. Scan known localhost ports
    for (host, port, proxy_type) in CANDIDATES {
        let addr = format!("{}:{}", host, port);
        let sockaddr = match addr.to_socket_addrs().ok().and_then(|mut a| a.next()) {
            Some(a) => a,
            None => continue,
        };

        let stream = match TcpStream::connect_timeout(&sockaddr, Duration::from_millis(TCP_TIMEOUT_MS))
        {
            Ok(s) => s,
            Err(_) => continue,
        };
        drop(stream);

        if *proxy_type == "http" && verify_http_proxy(host, *port) {
            return ProxyState {
                proxy_url: Some(format!("http://{}:{}", host, port)),
                proxy_type: Some("http".into()),
                port: Some(i64::from(*port)),
                verified: true,
                method: Some("tcp_scan".into()),
            };
        }

        if *proxy_type == "socks5" {
            return ProxyState {
                proxy_url: Some(format!("socks5://{}:{}", host, port)),
                proxy_type: Some("socks5".into()),
                port: Some(i64::from(*port)),
                verified: false,
                method: Some("tcp_scan".into()),
            };
        }
    }

    proxy_none()
}

/// Verify an HTTP proxy can tunnel to github.com:443 by sending an
/// HTTP CONNECT request and checking for a 200 response.
fn verify_http_proxy(host: &str, port: u16) -> bool {
    let addr = format!("{}:{}", host, port);
    let sockaddr = match addr.to_socket_addrs().ok().and_then(|mut a| a.next()) {
        Some(a) => a,
        None => return false,
    };

    let mut stream =
        match TcpStream::connect_timeout(&sockaddr, Duration::from_secs(VERIFY_TIMEOUT_SECS)) {
            Ok(s) => s,
            Err(_) => return false,
        };

    stream
        .set_read_timeout(Some(Duration::from_secs(VERIFY_TIMEOUT_SECS)))
        .ok();

    let connect_req = "CONNECT github.com:443 HTTP/1.1\r\nHost: github.com:443\r\n\r\n";
    if stream.write_all(connect_req.as_bytes()).is_err() {
        return false;
    }

    let mut buf = [0u8; 256];
    match stream.read(&mut buf) {
        Ok(n) if n > 0 => {
            let response = String::from_utf8_lossy(&buf[..n]);
            response.contains("200")
        }
        _ => false,
    }
}

/// Detect proxy settings from macOS System Preferences via `scutil --proxy`.
fn detect_system_proxy() -> Option<(String, u16)> {
    let output = Command::new("scutil").arg("--proxy").output().ok()?;

    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut http_enabled = false;
    let mut https_enabled = false;
    let mut http_proxy = String::new();
    let mut https_proxy = String::new();
    let mut http_port: u16 = 0;
    let mut https_port: u16 = 0;

    for line in stdout.lines() {
        let trimmed = line.trim();
        match trimmed {
            _ if trimmed.starts_with("HTTPProxyEnabled") => {
                http_enabled = trimmed.contains('1');
            }
            _ if trimmed.starts_with("HTTPProxy") && !trimmed.starts_with("HTTPProxyEnabled") => {
                http_proxy = trimmed
                    .splitn(2, ':')
                    .nth(1)
                    .unwrap_or("")
                    .trim()
                    .to_string();
            }
            _ if trimmed.starts_with("HTTPPort") => {
                http_port = trimmed
                    .splitn(2, ':')
                    .nth(1)
                    .unwrap_or("0")
                    .trim()
                    .parse()
                    .unwrap_or(0);
            }
            _ if trimmed.starts_with("HTTPSProxyEnabled") => {
                https_enabled = trimmed.contains('1');
            }
            _ if trimmed.starts_with("HTTPSProxy") && !trimmed.starts_with("HTTPSProxyEnabled") => {
                https_proxy = trimmed
                    .splitn(2, ':')
                    .nth(1)
                    .unwrap_or("")
                    .trim()
                    .to_string();
            }
            _ if trimmed.starts_with("HTTPSPort") => {
                https_port = trimmed
                    .splitn(2, ':')
                    .nth(1)
                    .unwrap_or("0")
                    .trim()
                    .parse()
                    .unwrap_or(0);
            }
            _ => {}
        }
    }

    if http_enabled && !http_proxy.is_empty() && http_port > 0 {
        return Some((http_proxy, http_port));
    }
    if https_enabled && !https_proxy.is_empty() && https_port > 0 {
        return Some((https_proxy, https_port));
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_proxy_returns_state() {
        let state = detect_proxy();
        assert!(!state.verified || state.proxy_url.is_some());
    }
}
