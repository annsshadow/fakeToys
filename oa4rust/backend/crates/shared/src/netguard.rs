// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! netguard — 远程 URL 拉取的 SSRF 防护（upload/with/url 族端点共用）。
//!
//! 防护面：
//! 1. scheme 白名单：仅 http/https；
//! 2. 目标 IP 黑名单：DNS 解析出的**每一个**地址都必须全局可路由（环回/私网/
//!    CGNAT/链路本地/组播/保留/文档段一律拒绝），防打内网与云元数据端点；
//! 3. 重定向：禁用 reqwest 自动跟随，手动逐跳校验（每跳重新过 1+2），上限 5 跳；
//! 4. 体积：Content-Length 预检 + 流式累计上限，超限即断；
//! 5. 超时：连接 10s、总时长 60s。
//!
//! 段位判断手写位比较（不依赖 `Ipv4Addr::is_shared` 等 1.87 才 stable 的方法）。

use std::net::IpAddr;
use std::time::Duration;

pub const MAX_REDIRECTS: usize = 5;
pub const MAX_BODY_BYTES: usize = 100 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    #[error("url scheme not allowed (http/https only)")]
    SchemeNotAllowed,
    #[error("url host is empty or invalid")]
    InvalidHost,
    #[error("url host resolves to a non-global (private/loopback/link-local) address")]
    PrivateAddress,
    #[error("too many redirects (limit {MAX_REDIRECTS})")]
    TooManyRedirects,
    #[error("remote body exceeds {MAX_BODY_BYTES} bytes limit")]
    BodyTooLarge,
    #[error("redirect location missing or invalid")]
    BadRedirect,
    #[error("fetch failed: {0}")]
    Http(String),
}

/// IPv4 目标段黑名单。
fn v4_denied(o: [u8; 4]) -> bool {
    o[0] == 0                                        // 0.0.0.0/8 "this network"
        || o[0] == 10                                // 10.0.0.0/8 私网
        || (o[0] == 100 && (o[1] & 0xC0) == 64)      // 100.64.0.0/10 CGNAT
        || o[0] == 127                               // 127.0.0.0/8 环回
        || (o[0] == 169 && o[1] == 254)              // 169.254.0.0/16 链路本地(云元数据)
        || (o[0] == 172 && (o[1] & 0xF0) == 16)      // 172.16.0.0/12 私网
        || (o[0] == 192 && o[1] == 168)              // 192.168.0.0/16 私网
        || (o[0] == 192 && o[1] == 0 && o[2] == 2)   // 192.0.2.0/24 TEST-NET-1
        || (o[0] == 198 && (o[1] & 0xFE) == 18)      // 198.18.0.0/15 基准测试
        || (o[0] == 198 && o[1] == 51 && o[2] == 100) // 198.51.100.0/24 TEST-NET-2
        || (o[0] == 203 && o[1] == 0 && o[2] == 113) // 203.0.113.0/24 TEST-NET-3
        || o[0] >= 224 // 224/4 组播 + 240/4 保留 + 广播
}

/// IPv6 目标段黑名单（含 v4 映射地址的递归判定）。
fn v6_denied(s: [u16; 8]) -> bool {
    let all_zero = s.iter().all(|&x| x == 0);
    let is_loopback = s[7] == 1 && s[..7].iter().all(|&x| x == 0); // ::1
    let is_v4_mapped = s[5] == 0xFFFF && s[..5].iter().all(|&x| x == 0); // ::ffff:a.b.c.d
    all_zero                                       // :: 未指定
        || is_loopback
        || (s[0] & 0xFE00) == 0xFC00               // fc00::/7 ULA
        || (s[0] & 0xFFC0) == 0xFE80               // fe80::/10 链路本地
        || (s[0] & 0xFF00) == 0xFF00               // ff00::/8 组播
        || (s[0] == 0x2001 && s[1] == 0x0DB8)      // 2001:db8::/32 文档
        || (is_v4_mapped
            && v4_denied([
                (s[6] >> 8) as u8,
                s[6] as u8,
                (s[7] >> 8) as u8,
                s[7] as u8,
            ]))
}

/// 单个 IP 是否允许作为抓取目标。
pub fn ip_allowed_for_fetch(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => !v4_denied(v4.octets()),
        IpAddr::V6(v6) => !v6_denied(v6.segments()),
    }
}

/// 校验 URL：scheme 白名单 + host 全部解析结果均为全局地址。
/// hostname 走 DNS 解析后逐 IP 判定（防域名 rebinding 到内网）。
pub async fn validate_target(url: &reqwest::Url) -> Result<(), FetchError> {
    match url.scheme() {
        "http" | "https" => {}
        _ => return Err(FetchError::SchemeNotAllowed),
    }
    let Some(host) = url.host_str() else {
        return Err(FetchError::InvalidHost);
    };
    let port = url.port_or_known_default().unwrap_or(80);
    // 字面量 IP 直接判定；hostname 解析后逐个判定。
    if let Ok(ip) = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
    {
        return if ip_allowed_for_fetch(ip) {
            Ok(())
        } else {
            Err(FetchError::PrivateAddress)
        };
    }
    let addrs = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| FetchError::InvalidHost)?;
    let mut any = false;
    for a in addrs {
        any = true;
        if !ip_allowed_for_fetch(a.ip()) {
            return Err(FetchError::PrivateAddress);
        }
    }
    if !any {
        return Err(FetchError::InvalidHost);
    }
    Ok(())
}

/// 带防护的远程抓取：手动跟随重定向（每跳完整校验），流式累计体积上限。
/// 返回 (最终 URL, 字节)。
pub async fn fetch_limited(
    client: &reqwest::Client,
    url: &str,
) -> Result<(String, Vec<u8>), FetchError> {
    let mut current = reqwest::Url::parse(url).map_err(|_| FetchError::InvalidHost)?;
    for _ in 0..=MAX_REDIRECTS {
        validate_target(&current).await?;
        let resp = client
            .get(current.clone())
            .send()
            .await
            .map_err(|e| FetchError::Http(e.to_string()))?;
        let status = resp.status();
        if status.is_redirection() {
            let loc = resp
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or(FetchError::BadRedirect)?;
            current = current.join(loc).map_err(|_| FetchError::BadRedirect)?;
            continue;
        }
        if !status.is_success() {
            return Err(FetchError::Http(format!("remote answered {status}")));
        }
        if let Some(n) = resp.content_length() {
            if n as usize > MAX_BODY_BYTES {
                return Err(FetchError::BodyTooLarge);
            }
        }
        let mut body = Vec::new();
        let mut resp = resp;
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| FetchError::Http(e.to_string()))?
        {
            if body.len() + chunk.len() > MAX_BODY_BYTES {
                return Err(FetchError::BodyTooLarge);
            }
            body.extend_from_slice(&chunk);
        }
        return Ok((current.to_string(), body));
    }
    Err(FetchError::TooManyRedirects)
}

/// 抓取专用 client：禁自动重定向 + 双超时。
pub fn fetch_client() -> Result<reqwest::Client, FetchError> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| FetchError::Http(e.to_string()))
}

/// 从原始 URL 或（重定向后的）最终 URL 提取文件名：取路径最后一个非空段并
/// 百分号解码；都取不到时回退 `remote-file`。
pub fn filename_from_url(raw: &str, final_url: &str) -> String {
    for candidate in [final_url, raw] {
        let Ok(u) = reqwest::Url::parse(candidate) else {
            continue;
        };
        if let Some(seg) = u
            .path_segments()
            .and_then(|segs| segs.rev().find(|s| !s.is_empty()).map(|s| s.to_string()))
        {
            let decoded = urlencoding::decode(&seg)
                .map(|c| c.to_string())
                .unwrap_or(seg);
            if !decoded.is_empty() {
                return decoded;
            }
        }
    }
    "remote-file".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v4_private_ranges_denied() {
        for ip in [
            "0.1.2.3",
            "10.0.0.1",
            "100.64.0.1",
            "100.127.255.254",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "172.31.255.254",
            "192.168.1.1",
            "192.0.2.1",
            "198.18.0.1",
            "198.19.255.254",
            "198.51.100.7",
            "203.0.113.9",
            "224.0.0.1",
            "240.0.0.1",
            "255.255.255.255",
        ] {
            let ip: std::net::Ipv4Addr = ip.parse().unwrap();
            assert!(!ip_allowed_for_fetch(IpAddr::V4(ip)), "{ip} must be denied");
        }
    }

    #[test]
    fn v4_global_ranges_allowed() {
        for ip in [
            "8.8.8.8",
            "1.1.1.1",
            "172.32.0.1",
            "100.128.0.1",
            "11.0.0.1",
            "198.20.0.1",
        ] {
            let ip: std::net::Ipv4Addr = ip.parse().unwrap();
            assert!(ip_allowed_for_fetch(IpAddr::V4(ip)), "{ip} must be allowed");
        }
    }

    #[test]
    fn v6_private_ranges_denied() {
        for ip in [
            "::",
            "::1",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "ff02::1",
            "2001:db8::1",
        ] {
            let ip: std::net::Ipv6Addr = ip.parse().unwrap();
            assert!(!ip_allowed_for_fetch(IpAddr::V6(ip)), "{ip} must be denied");
        }
        // v4 映射私网
        let mapped: std::net::Ipv6Addr = "::ffff:10.0.0.1".parse().unwrap();
        assert!(!ip_allowed_for_fetch(IpAddr::V6(mapped)));
    }

    #[test]
    fn v6_global_allowed() {
        let ip: std::net::Ipv6Addr = "2606:4700::1".parse().unwrap();
        assert!(ip_allowed_for_fetch(IpAddr::V6(ip)));
        let mapped: std::net::Ipv6Addr = "::ffff:8.8.8.8".parse().unwrap();
        assert!(ip_allowed_for_fetch(IpAddr::V6(mapped)));
    }

    #[tokio::test]
    async fn validate_target_rejects_scheme_and_private_literals() {
        let client_ip = "http://127.0.0.1/x".parse::<reqwest::Url>().unwrap();
        assert!(matches!(
            validate_target(&client_ip).await,
            Err(FetchError::PrivateAddress)
        ));
        let metadata = "http://169.254.169.254/latest/meta-data"
            .parse::<reqwest::Url>()
            .unwrap();
        assert!(matches!(
            validate_target(&metadata).await,
            Err(FetchError::PrivateAddress)
        ));
        let v6 = "http://[::1]:8080/x".parse::<reqwest::Url>().unwrap();
        assert!(matches!(
            validate_target(&v6).await,
            Err(FetchError::PrivateAddress)
        ));
        for scheme in ["ftp://example.com/x", "file:///etc/passwd", "gopher://x/y"] {
            let u = scheme.parse::<reqwest::Url>().unwrap();
            assert!(matches!(
                validate_target(&u).await,
                Err(FetchError::SchemeNotAllowed)
            ));
        }
    }

    #[tokio::test]
    async fn validate_target_rejects_localhost_hostname() {
        // localhost 经 hosts 解析到 127.0.0.1，覆盖「hostname→DNS→私网」路径
        let u = "http://localhost/x".parse::<reqwest::Url>().unwrap();
        assert!(matches!(
            validate_target(&u).await,
            Err(FetchError::PrivateAddress)
        ));
    }

    #[tokio::test]
    async fn fetch_limited_rejects_private_target_before_request() {
        let client = fetch_client().unwrap();
        let err = fetch_limited(&client, "http://127.0.0.1:5432/").await;
        assert!(matches!(err, Err(FetchError::PrivateAddress)));
    }

    // ── 2026-10-29 覆盖率轮：validate_target 的 DNS 分支与 filename_from_url ──

    #[tokio::test]
    async fn validate_target_rejects_non_http_schemes() {
        let url = reqwest::Url::parse("ftp://8.8.8.8/file").unwrap();
        assert!(matches!(
            validate_target(&url).await,
            Err(FetchError::SchemeNotAllowed)
        ));
    }

    #[tokio::test]
    async fn validate_target_rejects_missing_host() {
        let url = reqwest::Url::parse("http:///path").unwrap();
        assert!(matches!(
            validate_target(&url).await,
            Err(FetchError::InvalidHost)
        ));
    }

    #[tokio::test]
    async fn validate_target_literal_ip_short_circuits_dns() {
        // 字面量 IP：全局地址放行、私网拒绝（不经 DNS）
        let public = reqwest::Url::parse("https://8.8.8.8/dns-query").unwrap();
        assert!(validate_target(&public).await.is_ok());
        let private = reqwest::Url::parse("http://10.1.2.3/x").unwrap();
        assert!(matches!(
            validate_target(&private).await,
            Err(FetchError::PrivateAddress)
        ));
    }

    #[tokio::test]
    async fn validate_target_unresolvable_hostname_is_invalid_host() {
        // 依赖标准 DNS：.invalid 是保留段，正常应无法解析 → InvalidHost。
        // 某些本机 DNS（通配符/劫持解析器）对 .invalid 也返回地址，此时判据不成立，
        // SKIP 而不是失败（与相邻 example.com 测试同款环境处理方式）。
        if let Ok(addrs) = tokio::net::lookup_host(("this-host-does-not-exist.invalid", 80)).await {
            if addrs.count() > 0 {
                eprintln!("SKIP: 本机 DNS 对 .invalid 保留段返回了解析结果");
                return;
            }
        }
        let url = reqwest::Url::parse("http://this-host-does-not-exist.invalid/x").unwrap();
        assert!(matches!(
            validate_target(&url).await,
            Err(FetchError::InvalidHost)
        ));
    }

    #[tokio::test]
    async fn validate_target_resolves_public_hostname() {
        // 依赖公网 DNS：example.com 解析结果必须全为全局地址 → 放行。
        // 某些受限网络（如 Docker 内建 DNS 返回 benchmark 保留段 198.18.x.x）
        // 无法解析到公网，此时 SKIP 而不是失败（判据本身无变化）。
        let Ok(addrs) = tokio::net::lookup_host(("example.com", 443)).await else {
            eprintln!("SKIP: no DNS resolution available");
            return;
        };
        if !addrs.into_iter().all(|a| ip_allowed_for_fetch(a.ip())) {
            eprintln!("SKIP: DNS 解析结果不含全局地址（受限网络）");
            return;
        }
        let url = reqwest::Url::parse("https://example.com/").unwrap();
        assert!(validate_target(&url).await.is_ok());
    }

    #[test]
    fn filename_from_url_prefers_final_url_and_decodes_percent() {
        assert_eq!(
            filename_from_url(
                "https://a.test/raw-name.bin",
                "https://cdn.test/dir/my%20file.txt",
            ),
            "my file.txt"
        );
    }

    #[test]
    fn filename_from_url_falls_back_to_raw_when_final_has_no_path() {
        assert_eq!(
            filename_from_url("https://a.test/dir/real.tar.gz", "https://b.test/"),
            "real.tar.gz"
        );
    }

    #[test]
    fn filename_from_url_falls_back_to_placeholder_when_both_empty() {
        assert_eq!(
            filename_from_url("https://a.test/", "https://b.test"),
            "remote-file"
        );
    }

    #[test]
    fn filename_from_url_skips_unparsable_candidate() {
        // final_url 不是合法 URL → 跳过该候选，回退 raw。
        assert_eq!(
            filename_from_url("https://a.test/dir/real.tar.gz", "not a url"),
            "real.tar.gz"
        );
        // 两个候选都无法解析 → 回退 remote-file。
        assert_eq!(
            filename_from_url("not a url", "also not a url"),
            "remote-file"
        );
    }

    #[tokio::test]
    async fn fetch_limited_follows_through_on_public_target() {
        // 离线环境跳过：本用例依赖公网可达且长期稳定的 example.com
        if tokio::net::lookup_host(("example.com", 443)).await.is_err() {
            eprintln!("SKIP: no DNS resolution available");
            return;
        }
        let client = fetch_client().unwrap();
        // 公网偶发抖动不该让门禁红：重试 3 次，持续失败按环境受限 SKIP 处理
        let mut result = None;
        for _ in 0..3 {
            match fetch_limited(&client, "https://example.com/").await {
                Ok(pair) => {
                    result = Some(pair);
                    break;
                }
                Err(e) => {
                    eprintln!("retry after fetch error: {e}");
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                }
            }
        }
        let Some((final_url, body)) = result else {
            eprintln!("SKIP: example.com persistently unreachable (network-limited environment)");
            return;
        };
        assert!(
            final_url.starts_with("https://example.com"),
            "最终 URL 应仍在源站（无重定向）：{final_url}"
        );
        assert!(!body.is_empty(), "example.com 的响应体不应为空");
    }

    #[tokio::test]
    async fn fetch_limited_reports_http_error_status() {
        // example.com 对任意未知路径稳定返回 404：覆盖「非成功状态码报错」分支。
        // 受限网络（Docker 内建 DNS 返回保留段）下无法验证该分支时 SKIP。
        let Ok(addrs) = tokio::net::lookup_host(("example.com", 443)).await else {
            eprintln!("SKIP: no DNS resolution available");
            return;
        };
        if !addrs.into_iter().all(|a| ip_allowed_for_fetch(a.ip())) {
            eprintln!("SKIP: DNS 解析结果不含全局地址（受限网络）");
            return;
        }
        let client = fetch_client().unwrap();
        let err = fetch_limited(
            &client,
            "https://example.com/definitely-not-a-real-page-oa4rust",
        )
        .await
        .expect_err("404 必须报错");
        assert!(
            matches!(err, FetchError::Http(_)),
            "非成功状态应映射为 Http 错误，实际: {err:?}"
        );
    }
}
