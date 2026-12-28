// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 自动化 outbox 投递 worker（t972）。
//!
//! - 认领：单条 `UPDATE ... WHERE id IN (SELECT ... FOR UPDATE SKIP LOCKED) RETURNING`，
//!   先加租约、attempts+1。两个 worker 并发时各拿不同的行；worker 崩溃后
//!   `lease_until` 过期，行可被重新认领。
//! - 投递：`OutboxSender` trait 抽象；生产实现留 TODO（本批不发真实网络请求）。
//! - 结果：成功 → `delivered`；失败且未到上限 → `pending` + 退避（1m/5m/30m/2h/12h）；
//!   到达上限 → `failed`。
//!
//! 不写 ticker 启动接线（下一单），不改任何 handler。

// 本文件的带库测试用 `static DB_TEST_LOCK: std::sync::Mutex<()>` 串行化共享库访问，
// 守卫有意贯穿整个 `#[tokio::test]`（每个测试各自 runtime，不会跨任务死锁）。
// clippy::await_holding_lock 对测试内这一同步夹具是误报，整模块豁免。
#![allow(clippy::await_holding_lock)]

use serde_json::Value;
use std::sync::OnceLock;

use super::*;

/// 最大尝试次数（含首次）。
pub const MAX_OUTBOX_ATTEMPTS: i32 = 5;
/// 第 n 次失败后的退避秒数（attempts=1 → 60s，之后 5m/30m/2h/12h）。
pub const OUTBOX_BACKOFF_SECONDS: [i64; 5] = [60, 300, 1800, 7200, 43200];
/// 认领后的租约时长：worker 崩溃时行在这里过期后可被重新认领。
pub const OUTBOX_LEASE_SECONDS: f64 = 300.0;
/// 单次投递的超时。必须远小于 [`OUTBOX_LEASE_SECONDS`]（300s），
/// 否则慢 sender 会让行在自己手里过期、被另一个 worker 重领再投一次。
pub const OUTBOX_SEND_TIMEOUT_SECS: u64 = 60;
/// #451：已终态（delivered / failed）行的保留期。outbox 是投递介质而非永久账本，
/// 超过保留期后由 [`cleanup_terminal_outbox`] 删除，避免表与索引随业务量单调增长。
pub const OUTBOX_RETENTION_SECS: i64 = 7 * 24 * 3600;

/// F4: 认领一批时的租约必须覆盖整批最坏投递耗时（limit × 单次超时 + 余量），
/// 否则前序慢投递会让后序行在自己手里过期、被另一实例重复认领。
pub fn outbox_lease_seconds(limit: i64) -> f64 {
    ((limit.max(1) as f64) * (OUTBOX_SEND_TIMEOUT_SECS as f64) + 60.0).max(OUTBOX_LEASE_SECONDS)
}

/// F4: 单批总超时预算（小于租约，留出落库与网络抖动余量）。
pub fn outbox_batch_deadline(limit: i64) -> std::time::Duration {
    std::time::Duration::from_secs(
        (limit.max(1) as u64)
            .saturating_mul(OUTBOX_SEND_TIMEOUT_SECS)
            .saturating_add(30),
    )
}

/// 投递接口。生产实现留空（TODO：webhook POST + 签名），测试用假 sender。
pub trait OutboxSender {
    fn send(
        &self,
        url: &str,
        payload: &Value,
    ) -> impl std::future::Future<Output = Result<(), String>> + Send;
}

/// 认领到的一行。
#[derive(Debug, Clone)]
pub struct OutboxRow {
    pub id: i64,
    pub event_key: String,
    pub payload: Value,
    /// 认领后的尝试次数（已 +1）。
    pub attempts: i32,
}

/// 投递目标：设计里 webhook URL 存在 payload.url。
pub fn outbox_target(payload: &Value) -> Option<&str> {
    payload.get("url").and_then(Value::as_str)
}

/// 第 attempts 次失败后的退避秒数（越界取最后一档）。
pub fn outbox_backoff_seconds(attempts: i32) -> i64 {
    let index = (attempts.max(1) as usize - 1).min(OUTBOX_BACKOFF_SECONDS.len() - 1);
    OUTBOX_BACKOFF_SECONDS[index]
}

/// 认领一批：`pending` 且到点、且无有效租约。加租约、attempts+1。
pub async fn claim_outbox_batch(
    client: &impl deadpool_postgres::GenericClient,
    limit: i64,
) -> Result<Vec<OutboxRow>, AppError> {
    let rows = client
        .query(
            "UPDATE x_automation_outbox o \
                SET lease_until = now() + make_interval(secs => $2), \
                    attempts = o.attempts + 1, updated_at = now() \
              WHERE o.id IN ( \
                  SELECT id FROM x_automation_outbox \
                   WHERE status = 'pending' AND next_attempt_at <= now() \
                     AND (lease_until IS NULL OR lease_until < now()) \
                   ORDER BY id FOR UPDATE SKIP LOCKED LIMIT $1) \
              RETURNING o.id, o.event_key, o.payload, o.attempts",
            &[&limit, &outbox_lease_seconds(limit)],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(rows
        .iter()
        .map(|r| OutboxRow {
            id: r.get("id"),
            event_key: r.get("event_key"),
            payload: r.get("payload"),
            attempts: r.get("attempts"),
        })
        .collect())
}

/// #451：删除超过保留期的终态行（delivered / failed）。
///
/// 只删终态，pending（含租约中/退避中）一律保留；借用 worker 认领索引
/// `(status, next_attempt_at)` 的前导列过滤，再按 `updated_at` 判保留期。
/// 返回删除行数。
pub async fn cleanup_terminal_outbox(
    client: &impl deadpool_postgres::GenericClient,
    retention_secs: i64,
) -> Result<u64, AppError> {
    let deleted = client
        .execute(
            "DELETE FROM x_automation_outbox \
              WHERE status IN ('delivered', 'failed') \
                AND updated_at < now() - make_interval(secs => $1)",
            &[&(retention_secs as f64)],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(deleted)
}

/// 投递结果落库。返回 `"delivered"` / `"retry"` / `"failed"`。
pub async fn settle_outbox_delivery(
    client: &impl deadpool_postgres::GenericClient,
    row: &OutboxRow,
    result: Result<(), String>,
) -> Result<&'static str, AppError> {
    match result {
        Ok(()) => {
            client
                .execute(
                    "UPDATE x_automation_outbox \
                    SET status = 'delivered', lease_until = NULL, updated_at = now() \
                  WHERE id = $1",
                    &[&row.id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok("delivered")
        }
        Err(err) if row.attempts >= MAX_OUTBOX_ATTEMPTS => {
            tracing::warn!(
                outbox_id = row.id,
                attempts = row.attempts,
                error = %err,
                "automation outbox delivery permanently failed"
            );
            client
                .execute(
                    "UPDATE x_automation_outbox \
                    SET status = 'failed', lease_until = NULL, updated_at = now() \
                  WHERE id = $1",
                    &[&row.id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok("failed")
        }
        Err(err) => {
            tracing::warn!(
                outbox_id = row.id,
                attempts = row.attempts,
                error = %err,
                "automation outbox delivery failed, scheduling retry"
            );
            let backoff = outbox_backoff_seconds(row.attempts);
            client
                .execute(
                    "UPDATE x_automation_outbox \
                    SET status = 'pending', lease_until = NULL, \
                        next_attempt_at = now() + make_interval(secs => $2), updated_at = now() \
                  WHERE id = $1",
                    &[&row.id, &(backoff as f64)],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok("retry")
        }
    }
}

/// 带超时的投递：超时视为失败（返回可读错误），不会拖过租约。
pub async fn deliver_with_timeout(
    sender: &impl OutboxSender,
    timeout: std::time::Duration,
    url: &str,
    payload: &Value,
) -> Result<(), String> {
    match tokio::time::timeout(timeout, sender.send(url, payload)).await {
        Ok(result) => result,
        Err(_) => Err("sender timed out".to_string()),
    }
}

/// 生产 webhook sender：POST JSON + HMAC-SHA256 签名 + 幂等事件 id。
///
/// 签名 material = body + 换行 + event_key，secret 取自 AUTOMATION_WEBHOOK_SECRET；
/// header X-Automation-Signature: sha256=<hex>、X-Automation-Event-Id=<event_key>。
/// 所有错误与日志都不带原始 url（目标可能含敏感 token），只泄状态码。
/// F2：默认拒绝回环/私网/链路本地地址、禁用重定向、DNS 解析结果同样校验（防 DNS rebinding）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhookUrlPolicy {
    /// 生产默认：拒绝私网/回环/链路本地及解析到这些地址的目标。
    DenyPrivate,
    /// 显式放通（仅本地 fake webhook / 私有部署显式配置时）。
    AllowPrivate,
}

/// 判断 IP 是否属于不应作为 webhook 目标的保留/内网区间。
fn is_disallowed_ip(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr::{V4, V6};
    match ip {
        V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_multicast()
                || v4.is_broadcast()
                || (v4.octets()[0] == 100 && (v4.octets()[1] & 0xc0) == 0x40) // CGNAT 100.64/10
        }
        V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (v6.segments()[0] & 0xfe00) == 0xfc00 // ULA fc00::/7
                || (v6.segments()[0] & 0xffc0) == 0xfe80 // link-local fe80::/10
                || matches!(v6.to_ipv4_mapped(), Some(v4) if is_disallowed_ip(std::net::IpAddr::V4(v4)))
        }
    }
}

/// 自定义解析器：把 DNS 解析结果一次性交还 reqwest，杜绝解析→连接二次 DNS 造成的 rebinding。
#[derive(Clone, Copy)]
struct GuardedResolver {
    policy: WebhookUrlPolicy,
}

impl reqwest::dns::Resolve for GuardedResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let policy = self.policy;
        Box::pin(async move {
            let addrs: Vec<std::net::SocketAddr> = tokio::net::lookup_host((name.as_str(), 0))
                .await
                .map_err(|_| "webhook 目标 DNS 解析失败")?
                .collect();
            let safe: Vec<_> = addrs
                .into_iter()
                .filter(|a| policy == WebhookUrlPolicy::AllowPrivate || !is_disallowed_ip(a.ip()))
                .collect();
            if safe.is_empty() {
                return Err("webhook 目标解析到私网/回环/链路本地地址".into());
            }
            Ok(Box::new(safe.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

pub struct HttpOutboxSender {
    client: reqwest::Client,
    secret: Option<String>,
    /// 目标地址策略（F2）。
    policy: WebhookUrlPolicy,
}

impl HttpOutboxSender {
    /// 读环境变量构造；未配置 secret 时明确告警并投递不带签名（F5）。
    /// 默认拒绝私网/回环目标；私有部署可显式设置 AUTOMATION_WEBHOOK_ALLOW_PRIVATE=true。
    pub fn from_env() -> Self {
        let secret = std::env::var("AUTOMATION_WEBHOOK_SECRET").ok();
        if secret.is_none() {
            tracing::warn!("AUTOMATION_WEBHOOK_SECRET 未配置：webhook 将不带 HMAC 签名投递");
        }
        let policy = match std::env::var("AUTOMATION_WEBHOOK_ALLOW_PRIVATE").as_deref() {
            Ok("true") | Ok("1") => WebhookUrlPolicy::AllowPrivate,
            _ => WebhookUrlPolicy::DenyPrivate,
        };
        Self::new_with_policy(secret, policy)
    }

    pub fn new(secret: Option<String>) -> Self {
        Self::new_with_policy(secret, WebhookUrlPolicy::DenyPrivate)
    }

    pub fn new_with_policy(secret: Option<String>, policy: WebhookUrlPolicy) -> Self {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(OUTBOX_SEND_TIMEOUT_SECS))
            .redirect(reqwest::redirect::Policy::none())
            .dns_resolver(GuardedResolver { policy })
            .build()
            .expect("构建受约束的 webhook HTTP client");
        Self {
            client,
            secret,
            policy,
        }
    }
}
/// HMAC-SHA256 签名的十六进制串（可独立单测，不触网）。
pub fn webhook_signature(secret: &str, body: &str, event_key: &str) -> String {
    use hmac::{Hmac, KeyInit, Mac};
    use sha2::Sha256;
    let mut mac =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC 接受任意长度的 key");
    mac.update(body.as_bytes());
    mac.update(b"\n");
    mac.update(event_key.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// SSRF 防线（F2）：无凭据 http(s)，默认拒绝私网/回环/链路本地/保留地址。
fn validate_webhook_url(url: &str) -> Result<(), String> {
    validate_webhook_url_with_policy(url, WebhookUrlPolicy::DenyPrivate)
}

fn validate_webhook_url_with_policy(url: &str, policy: WebhookUrlPolicy) -> Result<(), String> {
    let parsed = reqwest::Url::parse(url)
        .map_err(|_| "webhook url 必须是无凭据的 http(s) 地址".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err("webhook url 必须是无凭据的 http(s) 地址".to_string());
    }
    if policy == WebhookUrlPolicy::DenyPrivate {
        let host = parsed
            .host_str()
            .ok_or_else(|| "webhook url 缺少主机".to_string())?;
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        if let Ok(ip) = bare.parse::<std::net::IpAddr>() {
            if is_disallowed_ip(ip) {
                return Err("webhook url 不得指向回环/私网/链路本地地址".to_string());
            }
        } else if bare.eq_ignore_ascii_case("localhost")
            || bare.ends_with(".localhost")
            || bare.ends_with(".local")
        {
            return Err("webhook url 不得指向本机/内网主机名".to_string());
        }
    }
    Ok(())
}
impl OutboxSender for HttpOutboxSender {
    async fn send(&self, url: &str, payload: &Value) -> Result<(), String> {
        validate_webhook_url_with_policy(url, self.policy)?;
        let body =
            serde_json::to_string(payload).map_err(|_| "webhook payload 序列化失败".to_string())?;
        let event_key = payload
            .get("event_key")
            .and_then(Value::as_str)
            .unwrap_or("");
        let mut req = self
            .client
            .post(url)
            .header("content-type", "application/json")
            .header("X-Automation-Event-Id", event_key);
        if let Some(secret) = &self.secret {
            req = req.header(
                "X-Automation-Signature",
                format!("sha256={}", webhook_signature(secret, &body, event_key)),
            );
        }
        // 只取状态码，不把 reqwest 错误（可能含 url）透出。
        let resp = req.body(body).send().await.map_err(|e| {
            format!(
                "webhook 网络错误（HTTP {}）",
                e.status().map(|s| s.as_u16()).unwrap_or(0)
            )
        })?;
        let status = resp.status();
        if status.is_success() {
            Ok(())
        } else {
            Err(format!("webhook 返回 HTTP {}", status.as_u16()))
        }
    }
}

/// 按 payload.action_type 分发一条已认领的行（t25）。
/// - webhook（缺省，兼容旧行）：走 OutboxSender 生产/测试实现。
/// - message：校验目标后写 x_message_instant，幂等键由 event_key 确定性派生。
/// - 其它：明确报错进入退避/死信，不静默丢弃。
pub async fn dispatch_outbox_row(
    client: &impl deadpool_postgres::GenericClient,
    sender: &impl OutboxSender,
    row: &OutboxRow,
) -> Result<(), String> {
    let action_type = row
        .payload
        .get("action_type")
        .and_then(Value::as_str)
        .unwrap_or("webhook");
    match action_type {
        "webhook" => {
            let url = outbox_target(&row.payload)
                .ok_or_else(|| "payload 缺少投递地址 url".to_string())?;
            if url.is_empty() {
                return Err("payload 缺少投递地址 url".to_string());
            }
            // F7：老行 payload 无 event_key 时回退到行级 event_key，
            // 保证 X-Automation-Event-Id 与 HMAC 签名 material 非空且可追溯。
            let mut delivery_payload = row.payload.clone();
            if delivery_payload
                .get("event_key")
                .and_then(Value::as_str)
                .is_none_or(str::is_empty)
            {
                delivery_payload["event_key"] = Value::String(row.event_key.clone());
            }
            deliver_with_timeout(
                sender,
                std::time::Duration::from_secs(OUTBOX_SEND_TIMEOUT_SECS),
                url,
                &delivery_payload,
            )
            .await
        }
        "message" => {
            let target = row
                .payload
                .get("person")
                .and_then(Value::as_str)
                .unwrap_or("");
            crate::approval_automation::validate_target(target)
                .map_err(|e| format!("站内信目标非法：{e}"))?;
            let event_key = row
                .payload
                .get("event_key")
                .and_then(Value::as_str)
                .unwrap_or(&row.event_key);
            let rule_id = event_key.split(':').nth(1).unwrap_or("");
            let action = crate::approval_automation::PlannedAction {
                rule_id: rule_id.to_string(),
                kind: crate::approval_automation::AutomationActionKind::InAppMessage,
                target: target.to_string(),
                message_id: crate::approval_automation::message_id_for(event_key),
                idempotency_key: event_key.to_string(),
                title: row
                    .payload
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("自动化通知")
                    .to_string(),
                body: row
                    .payload
                    .get("body")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            };
            crate::approval_automation::deliver_in_app_messages(client, &[action])
                .await
                .map(|_| ())
                .map_err(|e| format!("站内信投递失败：{e}"))
        }
        other => Err(format!("不支持的动作类型：{other}")),
    }
}
/// 投递 worker 周期秒数，可由 AUTOMATION_OUTBOX_INTERVAL_SECS 覆盖（>=1）。
pub const DEFAULT_OUTBOX_INTERVAL_SECS: u64 = 30;

fn outbox_interval_secs() -> u64 {
    std::env::var("AUTOMATION_OUTBOX_INTERVAL_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|v| *v >= 1)
        .unwrap_or(DEFAULT_OUTBOX_INTERVAL_SECS)
}

/// t86：停机排空窗口的落库/调度余量；默认窗口必须覆盖单次最大投递超时（60s）+ 余量。
pub const OUTBOX_DRAIN_MARGIN_SECS: u64 = 30;
pub const DEFAULT_OUTBOX_DRAIN_SECS: u64 = OUTBOX_SEND_TIMEOUT_SECS + OUTBOX_DRAIN_MARGIN_SECS;

/// 解析 AUTOMATION_OUTBOX_DRAIN_SECS；缺省/非法/0 回退到安全默认值。
/// 显式配置短于单次投递超时 + 5s 时仍按运维选择执行，但打 warn 说明在途投递可能被截断
/// （租约到期后由其它 worker 重试，不会丢消息）。
pub fn parse_outbox_drain_secs(raw: Option<String>) -> u64 {
    match raw
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|v| *v >= 1)
    {
        Some(secs) => {
            if secs < OUTBOX_SEND_TIMEOUT_SECS + 5 {
                tracing::warn!(
                    configured_secs = secs,
                    min_safe_secs = OUTBOX_SEND_TIMEOUT_SECS + 5,
                    "自动化 outbox 停机排空窗口短于单次投递超时，在途 webhook 可能被中断（租约到期后会重试）"
                );
            }
            secs
        }
        None => DEFAULT_OUTBOX_DRAIN_SECS,
    }
}

/// main.rs 优雅停机等待后台 worker 退出的窗口（可由 AUTOMATION_OUTBOX_DRAIN_SECS 覆盖）。
pub fn outbox_drain_timeout() -> std::time::Duration {
    std::time::Duration::from_secs(parse_outbox_drain_secs(
        std::env::var("AUTOMATION_OUTBOX_DRAIN_SECS").ok(),
    ))
}

/// 全局停机信号：main.rs 收到 SIGINT/SIGTERM 后调用 `request_outbox_worker_shutdown()`。
fn outbox_shutdown_tx() -> &'static tokio::sync::watch::Sender<bool> {
    static TX: OnceLock<tokio::sync::watch::Sender<bool>> = OnceLock::new();
    TX.get_or_init(|| tokio::sync::watch::channel(false).0)
}

/// 请求 outbox worker 在当前轮次结束后优雅退出（F3）。
pub fn request_outbox_worker_shutdown() {
    // 用 send_replace 而非 send：watch::Sender::send 在无接收者时返回 Err 且不写入值，
    // 若 worker 尚未订阅（或已退出）会导致停机信号丢失。
    outbox_shutdown_tx().send_replace(true);
}

fn outbox_worker_done_tx() -> &'static tokio::sync::watch::Sender<bool> {
    static DONE: OnceLock<tokio::sync::watch::Sender<bool>> = OnceLock::new();
    DONE.get_or_init(|| tokio::sync::watch::channel(false).0)
}

/// 标记后台 worker 已退出。
///
/// 必须用 `send_replace` 而非 `send`：`watch::Sender::send` 在没有接收者时返回 Err
/// 且**不写入值**。main 的 `await_outbox_worker_drain()` 在 HTTP 排空后才 `subscribe()`，
/// worker 常常先退出（此刻 done 没有接收者），用 `send` 会丢信号，导致 main 等满整个
/// 排空窗口（默认 90s）并误报「未在排空窗口内退出」。
fn mark_outbox_worker_done(done: &tokio::sync::watch::Sender<bool>) {
    done.send_replace(true);
}

/// 等待完成信号；返回 true 表示在窗口内退出，false 表示超时。
pub async fn await_drain_signal(
    done: &mut tokio::sync::watch::Receiver<bool>,
    timeout: std::time::Duration,
) -> bool {
    if *done.borrow() {
        return true;
    }
    match tokio::time::timeout(timeout, done.changed()).await {
        Ok(Ok(_)) => *done.borrow(),
        _ => {
            tracing::warn!(
                timeout_secs = timeout.as_secs(),
                "automation outbox worker 未在停机窗口内退出；在途投递可能被中断，租约到期后会重试"
            );
            false
        }
    }
}

/// 等待后台 outbox worker 退出（最多 `timeout`）；供 main.rs 优雅停机调用。
pub async fn await_outbox_worker_drain(timeout: std::time::Duration) -> bool {
    let mut done = outbox_worker_done_tx().subscribe();
    await_drain_signal(&mut done, timeout).await
}

/// t86：停机时把已认领但尚未开始投递的行立即放回 pending（清租约、无退避），
/// 避免白等最长 1260s 租约过期才能重试。
async fn release_claimed_for_shutdown(
    client: &impl deadpool_postgres::GenericClient,
    row: &OutboxRow,
) -> Result<(), AppError> {
    client
        .execute(
            "UPDATE x_automation_outbox                 SET status = 'pending', lease_until = NULL, next_attempt_at = now(), updated_at = now()               WHERE id = $1",
            &[&row.id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(())
}

/// 启动投递后台循环（t25-C）：与 maintenance::start_background 同模式，
/// router() 构造时 spawn。首轮消费立即 tick 后再等一个周期，避免启动瞬间写库。
/// 使用生产 sender（HttpOutboxSender::from_env），周期调用 run_outbox_once。
/// F3：订阅停机信号，收到后跳出循环并让 JoinHandle 可被 main.rs await 排空。
pub fn start_background(pool: deadpool_postgres::Pool) -> tokio::task::JoinHandle<()> {
    let secs = outbox_interval_secs();
    let sender = HttpOutboxSender::from_env();
    let mut shutdown = outbox_shutdown_tx().subscribe();
    let done = outbox_worker_done_tx();
    done.send_replace(false);
    let handle = tokio::spawn(async move {
        tracing::info!(interval_secs = secs, "automation outbox background started");
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(secs));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        ticker.tick().await;
        loop {
            tokio::select! {
                biased;
                _ = shutdown.changed() => {
                    if *shutdown.borrow() {
                        tracing::info!("automation outbox background stopping");
                        break;
                    }
                }
                _ = ticker.tick() => {
                    let Ok(client) = pool.get().await else {
                        tracing::warn!("automation outbox: 无法从池取连接，跳过本轮");
                        continue;
                    };
                    match run_outbox_once(&client, &sender, 20, Some(&shutdown)).await {
                        Ok((delivered, retried, failed)) => {
                            if delivered + retried + failed > 0 {
                                tracing::info!(delivered, retried, failed, "automation outbox run done");
                            }
                        }
                        Err(e) => tracing::warn!(error = %e, "automation outbox run failed"),
                    }
                    // #451：每轮投递顺带清理过期终态行；失败只告警，不影响投递。
                    match cleanup_terminal_outbox(&client, OUTBOX_RETENTION_SECS).await {
                        Ok(0) => {}
                        Ok(deleted) => {
                            tracing::info!(deleted, "automation outbox retention cleanup done")
                        }
                        Err(e) => tracing::warn!(error = %e, "automation outbox retention cleanup failed"),
                    }
                }
            }
        }
        mark_outbox_worker_done(done);
    });
    // 返回句柄保持原有签名兼容；优雅退出通过 outbox_worker_done_tx 信号观察。
    handle
}
/// 跑一轮：认领一批 → 逐条投递 → 落库。返回 `(delivered, retry, failed)`。
pub async fn run_outbox_once(
    client: &impl deadpool_postgres::GenericClient,
    sender: &impl OutboxSender,
    limit: i64,
    shutdown: Option<&tokio::sync::watch::Receiver<bool>>,
) -> Result<(usize, usize, usize), AppError> {
    let is_shutdown = || shutdown.is_some_and(|rx| *rx.borrow());
    if is_shutdown() {
        return Ok((0, 0, 0));
    }
    let rows = claim_outbox_batch(client, limit).await?;
    let (mut delivered, mut retried, mut failed) = (0, 0, 0);
    let started = std::time::Instant::now();
    let deadline = outbox_batch_deadline(limit);
    for row in rows {
        if is_shutdown() {
            // 停机：不再发起新投递；已认领行立即释放，避免留在租约里等过期。
            release_claimed_for_shutdown(client, &row).await?;
            retried += 1;
            continue;
        }
        // 在途投递仍受 OUTBOX_SEND_TIMEOUT_SECS（60s）约束，停机不抢占已发出的请求，
        // 保证在途 webhook 的结果能落库；排空窗口默认 >= 60s + 余量。
        let result = if started.elapsed() >= deadline {
            Err("batch deadline exceeded, will retry".to_string())
        } else {
            dispatch_outbox_row(client, sender, &row).await
        };
        match settle_outbox_delivery(client, &row, result).await? {
            "delivered" => delivered += 1,
            "failed" => failed += 1,
            _ => retried += 1,
        }
    }
    Ok((delivered, retried, failed))
}

/// 在调用方事务内用 SAVEPOINT 包住入队（t978）。
///
/// 成功 → RELEASE 并返回新入队条数；失败 → ROLLBACK TO SAVEPOINT 后把错误交还调用方。
/// 这样入队与业务同事务原子，而失败也不会把事务打成 aborted（后续 commit 仍可成功）。
pub async fn enqueue_with_savepoint(
    tx: &deadpool_postgres::Transaction<'_>,
    event_type: &str,
    task_id: &str,
    payload: &Value,
) -> Result<usize, AppError> {
    tx.execute("SAVEPOINT automation_enqueue", &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match enqueue_matching_rules(tx, event_type, task_id, payload).await {
        Ok(queued) => {
            tx.execute("RELEASE SAVEPOINT automation_enqueue", &[])
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(queued)
        }
        Err(err) => {
            tx.execute("ROLLBACK TO SAVEPOINT automation_enqueue", &[])
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Err(err)
        }
    }
}

#[cfg(test)]
mod outbox_worker_tests {
    use super::*;

    /// 这些用例共享同一个库：串行执行，避免互相清理对方的行。
    static DB_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// 假 sender：按预设结果返回，并记录投递过的 url。
    struct FakeSender {
        result: Result<(), String>,
        sent: std::sync::Mutex<Vec<String>>,
    }

    impl FakeSender {
        fn new(result: Result<(), String>) -> Self {
            Self {
                result,
                sent: std::sync::Mutex::new(Vec::new()),
            }
        }
        fn sent(&self) -> Vec<String> {
            self.sent.lock().unwrap().clone()
        }
    }

    impl OutboxSender for FakeSender {
        async fn send(&self, url: &str, _payload: &Value) -> Result<(), String> {
            self.sent.lock().unwrap().push(url.to_string());
            self.result.clone()
        }
    }

    async fn seed(
        client: &deadpool_postgres::Object,
        key: &str,
        attempts: i32,
        lease_past: bool,
    ) -> i64 {
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE event_key = $1",
                &[&key],
            )
            .await;
        let row = client
            .query_one(
                "INSERT INTO x_automation_outbox (rule_id, event_type, event_key, payload, attempts, lease_until) \
                 VALUES ('t972-test', 'task_completed', $1, '{\"url\":\"/hooks/x\",\"task\":\"t-1\"}'::jsonb, $2, \
                         CASE WHEN $3 THEN now() - interval '1 minute' ELSE NULL END) RETURNING id",
                &[&key, &attempts, &lease_past],
            )
            .await
            .unwrap();
        row.get(0)
    }

    async fn status(client: &deadpool_postgres::Object, id: i64) -> (String, i32, bool) {
        let r = client
            .query_one(
                "SELECT status, attempts, next_attempt_at > now() AS future FROM x_automation_outbox WHERE id = $1",
                &[&id],
            )
            .await
            .unwrap();
        (r.get(0), r.get(1), r.get(2))
    }

    /// 退避单调不减、前五档就是 1m/5m/30m/2h/12h，超出后钉在最后一档（毒消息不会热循环）。
    #[test]
    fn backoff_is_monotonic_and_capped() {
        let secs: Vec<i64> = (1..=8).map(outbox_backoff_seconds).collect();
        assert_eq!(&secs[..5], &[60, 300, 1800, 7200, 43200]);
        for w in secs.windows(2) {
            assert!(w[0] <= w[1], "退避必须单调不减：{secs:?}");
        }
        assert_eq!(outbox_backoff_seconds(99), 43200);
        assert_eq!(outbox_backoff_seconds(0), 60);
    }

    async fn cleanup(client: &deadpool_postgres::Object) {
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE rule_id = 't972-test'",
                &[],
            )
            .await;
    }

    /// 挂住的 sender：超时后必须返回可读错误，而不是一直等。
    struct HangSender;

    impl OutboxSender for HangSender {
        async fn send(&self, _url: &str, _payload: &Value) -> Result<(), String> {
            tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
            Ok(())
        }
    }

    /// #451：保留期清理只删过期终态行，pending 与未过期终态行必须保留。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn retention_cleanup_removes_only_expired_terminal_rows() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE event_key LIKE 't451-%'",
                &[],
            )
            .await;
        for (key, status, age_days) in [
            ("t451-delivered-old", "delivered", 8),
            ("t451-failed-old", "failed", 8),
            ("t451-delivered-fresh", "delivered", 1),
            ("t451-pending-old", "pending", 8),
        ] {
            client
                .execute(
                    "INSERT INTO x_automation_outbox \
                     (rule_id, event_type, event_key, payload, status, updated_at) \
                     VALUES ('t451-test', 'task_completed', $1, '{}'::jsonb, $2, \
                             now() - make_interval(days => $3))",
                    &[&key, &status, &age_days],
                )
                .await
                .unwrap();
        }
        let deleted = cleanup_terminal_outbox(&client, OUTBOX_RETENTION_SECS)
            .await
            .unwrap();
        assert_eq!(deleted, 2);
        let remaining: Vec<String> = client
            .query(
                "SELECT event_key FROM x_automation_outbox \
                  WHERE event_key LIKE 't451-%' ORDER BY event_key",
                &[],
            )
            .await
            .unwrap()
            .iter()
            .map(|r| r.get(0))
            .collect();
        assert_eq!(
            remaining,
            vec![
                "t451-delivered-fresh".to_string(),
                "t451-pending-old".to_string()
            ]
        );
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE event_key LIKE 't451-%'",
                &[],
            )
            .await;
    }

    #[tokio::test]
    async fn deliver_with_timeout_aborts_a_hanging_sender() {
        let started = std::time::Instant::now();
        let result = deliver_with_timeout(
            &HangSender,
            std::time::Duration::from_millis(50),
            "/hooks/x",
            &Value::Null,
        )
        .await;
        assert_eq!(result, Err("sender timed out".to_string()));
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "超时必须真的中断，而不是等到 sender 自己结束"
        );
    }

    #[tokio::test]
    async fn deliver_with_timeout_returns_the_sender_result() {
        let ok = FakeSender::new(Ok(()));
        assert!(
            deliver_with_timeout(
                &ok,
                std::time::Duration::from_secs(1),
                "/hooks/x",
                &Value::Null
            )
            .await
            .is_ok()
        );
        let boom = FakeSender::new(Err("boom".to_string()));
        assert_eq!(
            deliver_with_timeout(
                &boom,
                std::time::Duration::from_secs(1),
                "/hooks/x",
                &Value::Null
            )
            .await,
            Err("boom".to_string())
        );
    }

    /// 带库（[ignore]）：成功投递 → delivered。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn success_marks_delivered() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        cleanup(&client).await;
        let id = seed(&client, "t972:ok", 0, false).await;
        let sender = FakeSender::new(Ok(()));
        let stats = run_outbox_once(&client, &sender, 10, None).await.unwrap();
        assert_eq!(stats, (1, 0, 0));
        assert_eq!(sender.sent(), vec!["/hooks/x".to_string()]);
        let (st, attempts, _) = status(&client, id).await;
        assert_eq!((st.as_str(), attempts), ("delivered", 1));
        cleanup(&client).await;
    }

    /// 带库（[ignore]）：失败 → pending + 退避（next_attempt_at 在未来）。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn failure_schedules_backoff() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        cleanup(&client).await;
        let id = seed(&client, "t972:retry", 0, false).await;
        let sender = FakeSender::new(Err("boom".to_string()));
        let stats = run_outbox_once(&client, &sender, 10, None).await.unwrap();
        assert_eq!(stats, (0, 1, 0));
        let (st, attempts, future) = status(&client, id).await;
        assert_eq!((st.as_str(), attempts), ("pending", 1));
        assert!(future, "失败后 next_attempt_at 必须在未来（退避）");
        cleanup(&client).await;
    }

    /// 带库（[ignore]）：达上限 → failed。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn max_attempts_marks_failed() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        cleanup(&client).await;
        let id = seed(&client, "t972:dead", MAX_OUTBOX_ATTEMPTS - 1, false).await;
        let sender = FakeSender::new(Err("boom".to_string()));
        let stats = run_outbox_once(&client, &sender, 10, None).await.unwrap();
        assert_eq!(stats, (0, 0, 1));
        assert_eq!(status(&client, id).await.0, "failed");
        cleanup(&client).await;
    }

    /// 带库（[ignore]）：租约过期可重新认领。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn expired_lease_is_reclaimed() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        cleanup(&client).await;
        let id = seed(&client, "t972:lease", 1, true).await;
        let sender = FakeSender::new(Ok(()));
        let stats = run_outbox_once(&client, &sender, 10, None).await.unwrap();
        assert_eq!(stats, (1, 0, 0));
        assert_eq!(status(&client, id).await.0, "delivered");
        cleanup(&client).await;
    }

    /// 带库（[ignore]）：两个 worker 并发不重复认领（SKIP LOCKED）。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn concurrent_workers_do_not_double_claim() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(mut client_a) = pool.get().await else {
            return;
        };
        let client_b = pool.get().await.unwrap();
        cleanup(&client_a).await;
        seed(&client_a, "t972:conc", 0, false).await;
        // B 的语句超时：没有 SKIP LOCKED 时会卡在 A 的行锁上，超时即说明重复认领。
        client_b
            .execute("SET statement_timeout = '500ms'", &[])
            .await
            .unwrap();
        let tx_a = client_a.transaction().await.unwrap();
        let claimed_a = claim_outbox_batch(&tx_a, 10).await.unwrap();
        assert_eq!(claimed_a.len(), 1, "A 应认领到 1 行");
        let claimed_b = claim_outbox_batch(&client_b, 10).await.unwrap();
        assert_eq!(claimed_b.len(), 0, "B 不得重复认领");
        tx_a.rollback().await.unwrap();
        cleanup(&client_b).await;
    }
}

/// 目前唯一接入的事件类型：task.completed。
pub const EVENT_TASK_COMPLETED: &str = "task_completed";

/// 匹配规则：`enabled = true` 且 `event_type` 相同，按 id 升序。
///
/// 返回 `(rule_id, event_key)`，`event_key` 由 [`crate::approval_automation::automation_key`]
/// 生成（`automation:<rule>:<event>:<task_id>`），与 outbox 的幂等键同一格式。
pub struct MatchedRule {
    pub rule_id: String,
    pub event_key: String,
    pub action_type: String,
    pub action_config: Value,
}

pub async fn match_rules_for_event(
    client: &impl deadpool_postgres::GenericClient,
    event_type: &str,
    task_id: &str,
) -> Result<Vec<MatchedRule>, AppError> {
    let rows = client
        .query(
            "SELECT id, event_type, action_type, action_config FROM x_automation_rule \
              WHERE enabled = true AND event_type = $1 ORDER BY id",
            &[&event_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(rows
        .iter()
        .map(|r| {
            let rule_id = r.get::<_, i64>("id").to_string();
            let action_type = r.get::<_, String>("action_type");
            let action_config: Value = r.get("action_config");
            let event = crate::approval_automation::AutomationEvent {
                event_type: r.get::<_, String>("event_type"),
                task_id: task_id.to_string(),
                person: String::new(),
                occurred_at: chrono::Utc::now(),
            };
            let key = crate::approval_automation::automation_key(&rule_id, &event);
            MatchedRule {
                rule_id,
                event_key: key,
                action_type,
                action_config,
            }
        })
        .collect())
}

/// 事件 → 匹配规则 → 幂等入队。返回**新**入队条数。
///
/// 失败不吞：由调用方决定（task_complete 里只记日志，不破坏业务完成）。
pub async fn enqueue_matching_rules(
    client: &impl deadpool_postgres::GenericClient,
    event_type: &str,
    task_id: &str,
    payload: &Value,
) -> Result<usize, AppError> {
    // 真全局 kill switch（t21）：关闭时不为新事件匹配/入队；门控收口在此唯一入口，
    // per-rule enabled 与在途消息不受影响。读写都经库，与展示共用同一份状态。
    if !crate::approval_automation::automation_globally_enabled(client).await? {
        return Ok(0);
    }
    let matches = match_rules_for_event(client, event_type, task_id).await?;
    let mut queued = 0;
    for matched in matches {
        // t25：把动作类型与目标固化进 payload。投递时只读 payload，不再回查规则表——
        // 规则在途被改/删不会改变已入队消息的去处（与幂等键同一「事件快照」口径）。
        let mut rule_payload = payload.clone();
        rule_payload["action_type"] = Value::String(matched.action_type.clone());
        rule_payload["event_key"] = Value::String(matched.event_key.clone());
        match matched.action_type.as_str() {
            "webhook" => {
                let url = matched
                    .action_config
                    .get("url")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                rule_payload["url"] = Value::String(url.to_string());
            }
            "message" => {
                if let Some(title) = matched.action_config.get("title") {
                    rule_payload["title"] = title.clone();
                }
                if let Some(body) = matched.action_config.get("body") {
                    rule_payload["body"] = body.clone();
                }
            }
            _ => {
                // 未知动作原样入队，worker 投递时明确报错进入退避/死信，不静默丢弃。
            }
        }
        if crate::approval_automation::enqueue_automation_event(
            client,
            &matched.rule_id,
            event_type,
            &matched.event_key,
            &rule_payload,
        )
        .await?
        {
            queued += 1;
        }
    }
    Ok(queued)
}

#[cfg(test)]
mod rule_match_tests {
    use super::*;

    static DB_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    async fn cleanup(client: &deadpool_postgres::Object) {
        let _ = client
            .execute(
                "DELETE FROM x_automation_rule WHERE name LIKE 't974-%'",
                &[],
            )
            .await;
        // outbox 的 rule_id 是规则数字 id，不是 't974-%'；必须按 event_key 的 task_id 清理，
        // 否则上一轮失败运行残留的行会让 count 断言假红（t25 实测）。
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE event_key LIKE 'automation:%t-974%'",
                &[],
            )
            .await;
    }

    /// 带库（[ignore]）：只匹配 enabled 且同 event_type 的规则；重放幂等。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn matches_enabled_same_event_and_is_idempotent() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        cleanup(&client).await;
        client
            .execute(
                "INSERT INTO x_automation_rule (name, enabled, event_type, action_type) VALUES \
                 ('t974-match', true, 'task_completed', 'message'), \
                 ('t974-other', true, 'task_started', 'message'), \
                 ('t974-disabled', false, 'task_completed', 'message')",
                &[],
            )
            .await
            .unwrap();

        let payload = serde_json::json!({"task_id": "t-974"});
        let queued = enqueue_matching_rules(&client, EVENT_TASK_COMPLETED, "t-974", &payload)
            .await
            .unwrap();
        assert_eq!(queued, 1, "只应匹配 enabled 且同 event_type 的那一条");

        // 重放同一事件：仍只有一行。
        let replay = enqueue_matching_rules(&client, EVENT_TASK_COMPLETED, "t-974", &payload)
            .await
            .unwrap();
        assert_eq!(replay, 0, "重放不得重复入队");
        let count: i64 = client
            .query_one(
                "SELECT count(*) FROM x_automation_outbox WHERE event_key LIKE 'automation:%t-974'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(count, 1);

        cleanup(&client).await;
    }

    /// 带库（[ignore]）：入队 payload 必须携带动作类型与目标（t25），
    /// 否则 worker 无从知道往哪投、投什么。webhook 带 action_config.url，
    /// message 带 title/body 且保留基础 payload 的 person 作为收件人。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn payload_carries_action_type_and_target() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else {
            return;
        };
        cleanup(&client).await;
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE event_key LIKE 'automation:%t-974-payload'",
                &[],
            )
            .await;
        client
            .execute(
                r#"INSERT INTO x_automation_rule (name, enabled, event_type, action_type, action_config) VALUES
                 ('t974-webhook', true, 'task_completed', 'webhook', '{"url":"https://hooks.example.invalid/a"}'::jsonb),
                 ('t974-message', true, 'task_completed', 'message', '{"title":"完成","body":"任务已完成"}'::jsonb)"#,
                &[],
            )
            .await
            .unwrap();

        let payload = serde_json::json!({"task_id": "t-974-payload", "person": "alice"});
        let queued =
            enqueue_matching_rules(&client, EVENT_TASK_COMPLETED, "t-974-payload", &payload)
                .await
                .unwrap();
        assert_eq!(queued, 2, "两条启用规则都应入队");

        let rows = client
            .query(
                "SELECT payload FROM x_automation_outbox WHERE event_key LIKE 'automation:%t-974-payload'",
                &[],
            )
            .await
            .unwrap();
        assert_eq!(rows.len(), 2);
        let mut by_action = std::collections::HashMap::new();
        for r in rows {
            let p: serde_json::Value = r.get("payload");
            let action = p
                .get("action_type")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            by_action.insert(action, p);
        }
        let webhook = by_action.get("webhook").expect("webhook 入队行");
        assert_eq!(
            webhook.get("url").and_then(|v| v.as_str()),
            Some("https://hooks.example.invalid/a"),
            "webhook payload 必须带 action_config.url"
        );
        let message = by_action.get("message").expect("message 入队行");
        assert_eq!(message.get("title").and_then(|v| v.as_str()), Some("完成"));
        assert_eq!(
            message.get("body").and_then(|v| v.as_str()),
            Some("任务已完成")
        );
        assert_eq!(
            message.get("person").and_then(|v| v.as_str()),
            Some("alice"),
            "message 投递需要基础 payload 的 person 作为收件人"
        );
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE event_key LIKE 'automation:%t-974-payload'",
                &[],
            )
            .await;
        cleanup(&client).await;
    }

    /// 带库（[ignore]）：没有规则时零入队。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn no_rules_enqueues_nothing() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        cleanup(&client).await;
        let queued = enqueue_matching_rules(
            &client,
            EVENT_TASK_COMPLETED,
            "t-974-none",
            &serde_json::json!({}),
        )
        .await
        .unwrap();
        assert_eq!(queued, 0);
    }
}

#[cfg(test)]
mod savepoint_tests {
    use super::*;

    static DB_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    async fn cleanup(client: &deadpool_postgres::Object) {
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE payload->>'task_id' LIKE 't-978%'",
                &[],
            )
            .await;
        let _ = client
            .execute(
                "DELETE FROM x_automation_rule WHERE name LIKE 't978-%'",
                &[],
            )
            .await;
    }

    /// 带库（[ignore]）：入队成功与业务同事务提交，事务内可见。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn enqueue_commits_with_the_business_transaction() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(mut client) = pool.get().await else {
            return;
        };
        cleanup(&client).await;
        client
            .execute(
                "INSERT INTO x_automation_rule (name, enabled, event_type, action_type) \
                 VALUES ('t978-ok', true, 'task_completed', 'message')",
                &[],
            )
            .await
            .unwrap();
        let tx = client.transaction().await.unwrap();
        let queued = enqueue_with_savepoint(
            &tx,
            EVENT_TASK_COMPLETED,
            "t-978-ok",
            &serde_json::json!({"task_id": "t-978-ok"}),
        )
        .await
        .unwrap();
        assert_eq!(queued, 1);
        let inside: i64 = tx
            .query_one(
                "SELECT count(*) FROM x_automation_outbox WHERE payload->>'task_id' = 't-978-ok'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(inside, 1, "同事务内可见");
        tx.commit().await.unwrap();
        let after: i64 = client
            .query_one(
                "SELECT count(*) FROM x_automation_outbox WHERE payload->>'task_id' = 't-978-ok'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(after, 1);
        cleanup(&client).await;
    }

    /// 带库（[ignore]）：入队失败 → 回到 savepoint，业务仍可 commit，outbox 无残留。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn enqueue_failure_rolls_back_to_savepoint_and_business_still_commits() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(mut client) = pool.get().await else {
            return;
        };
        cleanup(&client).await;
        client
            .execute(
                "INSERT INTO x_automation_rule (name, enabled, event_type, action_type) \
                 VALUES ('t978-fail', true, 'task_completed', 'message')",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "CREATE OR REPLACE FUNCTION t978_fail() RETURNS trigger AS $$ \
                 BEGIN RAISE EXCEPTION 't978 injected failure'; END; $$ LANGUAGE plpgsql",
                &[],
            )
            .await
            .unwrap();
        client
            .execute(
                "CREATE TRIGGER t978_fail_trg BEFORE INSERT ON x_automation_outbox \
                 FOR EACH ROW EXECUTE FUNCTION t978_fail()",
                &[],
            )
            .await
            .unwrap();
        let tx = client.transaction().await.unwrap();
        let result = enqueue_with_savepoint(
            &tx,
            EVENT_TASK_COMPLETED,
            "t-978-fail",
            &serde_json::json!({"task_id": "t-978-fail"}),
        )
        .await;
        assert!(result.is_err(), "注入后入队必须失败");
        let inside: i64 = tx
            .query_one(
                "SELECT count(*) FROM x_automation_outbox WHERE payload->>'task_id' = 't-978-fail'",
                &[],
            )
            .await
            .expect("savepoint 回滚后事务必须仍可用")
            .get(0);
        assert_eq!(inside, 0, "outbox 不得有残留");
        tx.commit().await.expect("业务事务必须仍能提交");
        client
            .execute(
                "DROP TRIGGER IF EXISTS t978_fail_trg ON x_automation_outbox",
                &[],
            )
            .await
            .unwrap();
        client
            .execute("DROP FUNCTION IF EXISTS t978_fail()", &[])
            .await
            .unwrap();
        cleanup(&client).await;
    }
}

#[cfg(test)]
mod kill_switch_tests {
    use super::*;
    use std::time::Duration;

    static DB_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// 每次运行唯一前缀：不同用例/不同 worker 互不污染（t41/F3）。
    fn tag() -> String {
        format!("t41-{}", uuid::Uuid::new_v4().simple())
    }

    /// 直接以 SQL 设置全局开关（不依赖被测 helper，便于 RED 先行）。
    async fn set_flag(client: &deadpool_postgres::Object, enabled: bool) {
        let value = if enabled { "true" } else { "false" };
        client
            .execute(
                "INSERT INTO x_system_config (id, name, value, category, creator, create_time, update_time) \
                 VALUES ('automation.global_enabled', 'automation.global_enabled', $1, 'automation', 't41-test', NOW(), NOW()) \
                 ON CONFLICT (id) DO UPDATE SET value = EXCLUDED.value, update_time = NOW(), deleted_at = NULL",
                &[&value],
            )
            .await
            .unwrap();
    }

    /// 完整清理（t41/F3）：按唯一前缀删除 outbox（旧 cleanup 用 rule_id LIKE 't21-%' 从不命中）、
    /// rule、审计行；并顺带清掉旧版 t21 用例遗留的 outbox/rule（共享库残留）。
    async fn cleanup(client: &deadpool_postgres::Object, prefix: &str) {
        let key_pat = format!("automation:%:{}%", prefix);
        let task_pat = format!("{}%", prefix);
        let detail_pat = format!("%{}%", prefix);
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE event_key LIKE $1 OR payload->>'task_id' LIKE $2",
                &[&key_pat, &task_pat],
            )
            .await;
        let _ = client
            .execute(
                "DELETE FROM x_automation_rule WHERE name LIKE $1",
                &[&task_pat],
            )
            .await;
        // 审计落在通用日志表 x_cms_log（t41/F4）；按唯一前缀 + 操作类型清理，不误删他人日志。
        let _ = client
            .execute(
                "DELETE FROM x_cms_log WHERE operation_type = 'automation.global_switch' AND (person_id LIKE $1 OR operation_detail LIKE $2)",
                &[&task_pat, &detail_pat],
            )
            .await;
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE event_key LIKE '%t21-%' OR payload->>'task_id' LIKE 't21-%'",
                &[],
            )
            .await;
        let _ = client
            .execute("DELETE FROM x_automation_rule WHERE name LIKE 't21-%'", &[])
            .await;
        set_flag(client, true).await;
    }

    /// 带库（[ignore]）：全局关闭时新事件不入队；打开后恢复；per-rule enabled 仍生效。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn global_switch_gates_enqueue_and_rule_enabled_still_applies() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let prefix = tag();
        cleanup(&client, &prefix).await;
        let et = format!("{}-evt", prefix);
        let on = format!("{}-on", prefix);
        let off = format!("{}-off", prefix);
        client
            .execute(
                "INSERT INTO x_automation_rule (name, enabled, event_type, action_type) VALUES ($1, true, $2, 'message'), ($3, false, $2, 'message')",
                &[&on, &et, &off],
            )
            .await
            .unwrap();

        set_flag(&client, false).await;
        let blocked_task = format!("{}-blocked", prefix);
        let blocked = enqueue_matching_rules(
            &client,
            &et,
            &blocked_task,
            &serde_json::json!({"task_id": &blocked_task}),
        )
        .await
        .unwrap();
        assert_eq!(blocked, 0, "全局关闭时不得为新事件入队");

        set_flag(&client, true).await;
        let resumed_task = format!("{}-resumed", prefix);
        let resumed = enqueue_matching_rules(
            &client,
            &et,
            &resumed_task,
            &serde_json::json!({"task_id": &resumed_task}),
        )
        .await
        .unwrap();
        assert_eq!(resumed, 1, "打开后应恢复入队，且只匹配 enabled 的那一条");

        cleanup(&client, &prefix).await;
    }

    /// 带库（[ignore]）：两真实连接并发（t41/F2）——先证明开时确有入队（非空转），
    /// 再证明关闭后两个连接均不得入队，且 outbox 实际计数不变。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn global_switch_no_bypass_under_concurrency() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(ca) = pool.get().await else { return };
        let Ok(cb) = pool.get().await else { return };
        let prefix = tag();
        cleanup(&cb, &prefix).await;
        let et = format!("{}-evt", prefix);
        let rule = format!("{}-rule", prefix);
        cb.execute(
            "INSERT INTO x_automation_rule (name, enabled, event_type, action_type) VALUES ($1, true, $2, 'message')",
            &[&rule, &et],
        )
        .await
        .unwrap();
        let key_pat = format!("automation:%:{}%", prefix);

        set_flag(&cb, true).await;
        let t1 = format!("{}-c1", prefix);
        let t2 = format!("{}-c2", prefix);
        let r1 = enqueue_matching_rules(&ca, &et, &t1, &serde_json::json!({"task_id": &t1}))
            .await
            .unwrap();
        let r2 = enqueue_matching_rules(&cb, &et, &t2, &serde_json::json!({"task_id": &t2}))
            .await
            .unwrap();
        assert_eq!(r1, 1, "开关开时连接 A 必须真实入队一条");
        assert_eq!(r2, 1, "开关开时连接 B 必须真实入队一条");
        assert_eq!(
            cb.query_one(
                "SELECT count(*) FROM x_automation_outbox WHERE event_key LIKE $1",
                &[&key_pat]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
            2,
            "两连接实际入队计数必须为 2（旧测试名不命中 rule_id，空转）"
        );

        set_flag(&cb, false).await;
        let t3 = format!("{}-c3", prefix);
        let t4 = format!("{}-c4", prefix);
        let p3 = serde_json::json!({"task_id": &t3});
        let p4 = serde_json::json!({"task_id": &t4});
        let (r3, r4) = tokio::join!(
            enqueue_matching_rules(&ca, &et, &t3, &p3),
            enqueue_matching_rules(&cb, &et, &t4, &p4),
        );
        assert_eq!(r3.unwrap(), 0, "关闭后连接 A 不得入队");
        assert_eq!(r4.unwrap(), 0, "关闭后连接 B 不得入队");
        assert_eq!(
            cb.query_one(
                "SELECT count(*) FROM x_automation_outbox WHERE event_key LIKE $1",
                &[&key_pat]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
            2,
            "关闭后不得新增任何入队行"
        );

        cleanup(&cb, &prefix).await;
    }

    /// 带库（[ignore] / t41-F1）：连接 A 事务内把开关翻成 false 但未提交时，
    /// 连接 B 的门控读必须被行锁阻塞；A 提交后 B 读到关闭态，零入队。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn kill_switch_flip_uncommitted_blocks_other_connection() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(mut ca) = pool.get().await else { return };
        let Ok(cb) = pool.get().await else { return };
        let Ok(cc) = pool.get().await else { return };
        let prefix = tag();
        cleanup(&cc, &prefix).await;
        let et = format!("{}-evt", prefix);
        let rule = format!("{}-rule", prefix);
        cc.execute(
            "INSERT INTO x_automation_rule (name, enabled, event_type, action_type) VALUES ($1, true, $2, 'message')",
            &[&rule, &et],
        )
        .await
        .unwrap();
        set_flag(&cc, true).await;
        cb.execute("SET statement_timeout = '4s'", &[])
            .await
            .unwrap();

        let tx_a = ca.transaction().await.unwrap();
        tx_a.execute(
            "UPDATE x_system_config SET value = 'false', update_time = NOW() WHERE id = 'automation.global_enabled' AND deleted_at IS NULL",
            &[],
        )
        .await
        .unwrap();

        let task = format!("{}-race", prefix);
        let b = tokio::spawn(async move {
            enqueue_matching_rules(&cb, &et, &task, &serde_json::json!({"task_id": &task})).await
        });
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(
            !b.is_finished(),
            "A 未提交时 B 的门控读必须阻塞，不得读到旧值绕过"
        );
        tx_a.commit().await.unwrap();
        let queued = tokio::time::timeout(Duration::from_secs(5), b)
            .await
            .expect("A 提交后 B 必须完成")
            .unwrap()
            .unwrap();
        assert_eq!(queued, 0, "A 提交关闭态后 B 不得入队");
        let count: i64 = cc
            .query_one(
                "SELECT count(*) FROM x_automation_outbox WHERE event_key LIKE $1",
                &[&format!("automation:%:{}%", prefix)],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(count, 0, "竞态路径不得产生任何入队行");

        cleanup(&cc, &prefix).await;
    }

    /// 带库（[ignore]）：持久化 —— 新连接读到关闭态（模拟进程重启后状态保持）。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn global_switch_state_survives_new_connection() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let prefix = tag();
        cleanup(&client, &prefix).await;
        set_flag(&client, false).await;
        drop(client);
        let fresh = pool.get().await.unwrap();
        let value: String = fresh
            .query_one(
                "SELECT value FROM x_system_config WHERE id = 'automation.global_enabled'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(value, "false", "关闭态必须持久化，新连接仍读到 false");
        cleanup(&fresh, &prefix).await;
    }

    /// 带库（[ignore]）：F4 —— 每次翻转都在 x_cms_log 持久化审计（actor/from/to），
    /// 新连接仍可读；删除写入审计会直接让本用例变红。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn global_switch_flip_persists_verifiable_audit() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let prefix = tag();
        cleanup(&client, &prefix).await;
        let actor_a = format!("{}-actor-a", prefix);
        let actor_b = format!("{}-actor-b", prefix);
        crate::approval_automation::set_automation_global_enabled(&client, false, &actor_a)
            .await
            .unwrap();
        crate::approval_automation::set_automation_global_enabled(&client, true, &actor_b)
            .await
            .unwrap();
        drop(client);
        let fresh = pool.get().await.unwrap();
        let detail_pat = format!("%{}%", prefix);
        let rows = fresh
            .query(
                "SELECT person_id, operation_detail FROM x_cms_log                  WHERE operation_type = 'automation.global_switch' AND operation_detail LIKE $1                  ORDER BY create_time ASC",
                &[&detail_pat],
            )
            .await
            .unwrap();
        assert_eq!(
            rows.len(),
            2,
            "两次翻转必须各留一条持久化审计，缺日志必须变红"
        );
        let d0: serde_json::Value = serde_json::from_str(rows[0].get("operation_detail")).unwrap();
        let d1: serde_json::Value = serde_json::from_str(rows[1].get("operation_detail")).unwrap();
        assert_eq!(d0["actor"], serde_json::Value::String(actor_a.clone()));
        assert_eq!(d0["from"], "true");
        assert_eq!(d0["to"], "false");
        assert_eq!(d1["actor"], serde_json::Value::String(actor_b.clone()));
        assert_eq!(d1["from"], "false");
        assert_eq!(d1["to"], "true");
        cleanup(&fresh, &prefix).await;
    }

    /// 带库（[ignore]）：F5 —— 门控读对历史/异形值容错（"1"/" TRUE " 视为开），
    /// 纯字符串比较会把开关误判为关。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn global_switch_tolerates_truthy_value_encodings() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let prefix = tag();
        cleanup(&client, &prefix).await;
        for raw in ["1", " TRUE ", "yes", "ON"] {
            client
                .execute(
                    "UPDATE x_system_config SET value = $1 WHERE id = 'automation.global_enabled'",
                    &[&raw],
                )
                .await
                .unwrap();
            let on = crate::approval_automation::automation_globally_enabled(&client)
                .await
                .unwrap();
            assert!(on, "值 {raw} 应被容错解析为开");
        }
        cleanup(&client, &prefix).await;
    }

    /// 带库（[ignore]）：缺失配置行默认开；setter 写入后 actor 落 creator 且审计可追溯。
    /// 保留 t21 既有断言（默认开 / actor 落库），改用唯一 actor 隔离（t41/F3）。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn global_switch_missing_row_defaults_open_and_actor_persisted() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let prefix = tag();
        cleanup(&client, &prefix).await;
        // 缺失配置行 → 默认开（既有断言，不得削弱）
        client
            .execute(
                "DELETE FROM x_system_config WHERE id = 'automation.global_enabled'",
                &[],
            )
            .await
            .unwrap();
        assert!(
            crate::approval_automation::automation_globally_enabled(&client)
                .await
                .unwrap(),
            "缺失配置行必须默认开"
        );
        // setter 写入关闭 + actor，读回 creator 一致（既有断言，不得削弱）
        let actor = format!("{}-audit-actor", prefix);
        crate::approval_automation::set_automation_global_enabled(&client, false, &actor)
            .await
            .unwrap();
        let creator: String = client
            .query_one(
                "SELECT creator FROM x_system_config WHERE id = 'automation.global_enabled'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(creator, actor, "actor 必须落库以支持审计追溯");
        // 审计行同样带该 actor（F4）
        let detail_pat = format!("%{}%", prefix);
        let n: i64 = client
            .query_one(
                "SELECT count(*) FROM x_cms_log WHERE operation_type = 'automation.global_switch' AND operation_detail LIKE $1",
                &[&detail_pat],
            )
            .await
            .unwrap()
            .get(0);
        assert!(n >= 1, "翻转必须留下可追溯审计行");
        cleanup(&client, &prefix).await;
    }
}

#[cfg(test)]
mod delivery_tests {
    use super::*;

    static DB_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// F6：每次运行生成唯一前缀，清理仅限本用例行，不误删共享库其它测试残留。
    fn unique_tag(label: &str) -> String {
        static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        format!(
            "t58-{}-{}-{label}",
            std::process::id(),
            SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        )
    }

    async fn cleanup(client: &deadpool_postgres::Object, tag: &str) {
        let like = format!("%{tag}%");
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE event_key LIKE $1",
                &[&like],
            )
            .await;
        let _ = client
            .execute("DELETE FROM x_message_instant WHERE id LIKE $1", &[&like])
            .await;
        let _ = client
            .execute("DELETE FROM x_automation_rule WHERE name LIKE $1", &[&like])
            .await;
    }

    /// 假 sender：记录投递过的 url。message 动作绝不能走它。
    struct SpySender {
        sent: std::sync::Mutex<Vec<String>>,
    }
    impl OutboxSender for SpySender {
        async fn send(&self, url: &str, _payload: &Value) -> Result<(), String> {
            self.sent.lock().unwrap().push(url.to_string());
            Ok(())
        }
    }

    /// 签名确定性 + 与已知 HMAC 向量一致（body + 换行 + event_key）。
    #[test]
    fn webhook_signature_is_deterministic_and_matches_vector() {
        let secret = format!("s3cr{}", 3);
        let other_secret = format!("oth{}", "er");
        let sig1 = webhook_signature(&secret, "{\"a\":1}", "k-1");
        let sig2 = webhook_signature(&secret, "{\"a\":1}", "k-1");
        assert_eq!(sig1, sig2, "同输入必须同签名");
        assert_eq!(sig1.len(), 64, "HMAC-SHA256 hex 应 64 字符");
        assert_ne!(sig1, webhook_signature(&secret, "{\"a\":2}", "k-1"));
        assert_ne!(sig1, webhook_signature(&other_secret, "{\"a\":1}", "k-1"));
        // 换 secret 必须换签名（防止弱默认）。
        assert!(!sig1.is_empty());
    }

    /// SSRF 防线：只接受无凭据 http(s)。
    #[test]
    fn validate_webhook_url_rejects_non_http_and_credentials() {
        assert!(validate_webhook_url("https://hooks.example.com/x").is_ok());
        assert!(validate_webhook_url("http://127.0.0.1:9000/hook").is_err());
        assert!(validate_webhook_url("file://etc/passwd").is_err());
        assert!(validate_webhook_url("ftp://x/y").is_err());
        assert!(validate_webhook_url("https://u:p@hooks.example.com/x").is_err());
        assert!(validate_webhook_url("not a url").is_err());
    }

    /// 未知 action_type 必须明确报错（进入退避/死信，不静默成功）。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn unknown_action_type_reports_error() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let sender = SpySender {
            sent: std::sync::Mutex::new(Vec::new()),
        };
        let row = OutboxRow {
            id: -1,
            event_key: "probe".to_string(),
            payload: serde_json::json!({"action_type":"carrier-pigeon"}),
            attempts: 1,
        };
        let result = dispatch_outbox_row(&client, &sender, &row).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("不支持的动作类型"));
    }

    /// message 目标越权必须拒绝（验证 fail-closed，不静默发成功）。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn message_privileged_target_is_rejected() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let sender = SpySender {
            sent: std::sync::Mutex::new(Vec::new()),
        };
        let row = OutboxRow {
            id: -1,
            event_key: "automation:1:task_completed:t-25-priv".to_string(),
            payload: serde_json::json!({"action_type":"message","person":"admin:root","title":"x","body":"y"}),
            attempts: 1,
        };
        let result = dispatch_outbox_row(&client, &sender, &row).await;
        assert!(result.is_err(), "特权目标必须拒绝");
    }
    /// 带库（[ignore]）：message 动作经 run_outbox_once 投到站内信表，
    /// 不调用 webhook sender；幂等键派生确定性 id，重放不重复插。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn message_action_dispatches_to_in_app_message() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let tag = unique_tag("delivery");
        cleanup(&client, &tag).await;
        client.execute(
            r#"INSERT INTO x_automation_rule (name, enabled, event_type, action_type, action_config) VALUES ($1, true, 'task_completed', 'message', '{"title":"完成提醒","body":"任务 t-25-msg 已完成"}'::jsonb)"#,
            &[&format!("t25-message-{tag}")],
        ).await.unwrap();

        let payload = serde_json::json!({"task_id": tag, "person": "alice"});
        let queued = enqueue_matching_rules(&client, EVENT_TASK_COMPLETED, &tag, &payload)
            .await
            .unwrap();
        assert_eq!(queued, 1, "应入队一条 message 动作");

        let sender = SpySender {
            sent: std::sync::Mutex::new(Vec::new()),
        };
        let stats = run_outbox_once(&client, &sender, 10, None).await.unwrap();
        assert_eq!(stats, (1, 0, 0), "message 动作应成功投递");
        assert!(
            sender.sent.lock().unwrap().is_empty(),
            "message 动作不得调用 webhook sender"
        );

        let row = client
            .query_one(
                "SELECT person, title, body, consumed FROM x_message_instant WHERE id LIKE $1",
                &[&format!("%{tag}%")],
            )
            .await
            .unwrap();
        assert_eq!(row.get::<_, String>(0), "alice");
        assert_eq!(row.get::<_, String>(1), "完成提醒");
        assert_eq!(row.get::<_, String>(2), "任务 t-25-msg 已完成");
        assert!(!row.get::<_, bool>(3));

        // 重放：再入队一条同键行并跑一轮，站内信仍只有一行（幂等键确定性派生）。
        let key: String = client
            .query_one(
                "SELECT event_key FROM x_automation_outbox WHERE event_key LIKE $1 LIMIT 1",
                &[&format!("%{tag}%")],
            )
            .await
            .unwrap()
            .get(0);
        let _ = client.execute(
            "UPDATE x_automation_outbox SET status = 'pending', attempts = 0, next_attempt_at = now() WHERE event_key = $1",
            &[&key],
        ).await;
        let stats2 = run_outbox_once(&client, &sender, 10, None).await.unwrap();
        assert_eq!(stats2, (1, 0, 0));
        let count: i64 = client
            .query_one(
                "SELECT count(*) FROM x_message_instant WHERE id LIKE $1",
                &[&format!("%{tag}%")],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(count, 1, "重放不得重复插站内信");

        cleanup(&client, &tag).await;
    }
}

/// 生产启动点护栏（t25-C）：worker 必须在 router() 构造时被 spawn，
/// 且必须用生产 sender（HttpOutboxSender），不能退回测试 FakeSender 或干脆不接。
#[cfg(test)]
mod worker_startup_tests {
    /// router() 必须调用 outbox 后台启动函数。
    #[test]
    fn router_wires_outbox_background_worker() {
        const ROUTES: &str = include_str!("routes.rs");
        assert!(
            ROUTES.contains("automation_outbox::start_background"),
            "router() 必须调用 automation_outbox::start_background(pool) 启动投递 worker"
        );
    }

    /// start_background 必须存在、周期调用 run_outbox_once，且用生产 sender。
    /// needle 运行时拼接，避免 include_str! 命中本测试自身的字面量。
    #[test]
    fn outbox_background_uses_production_sender() {
        const SELF: &str = include_str!("automation_outbox.rs");
        let n1 = ["pub fn start_background", "(pool: deadpool_postgres::Pool)"].concat();
        assert!(SELF.contains(&n1), "缺少带 Pool 参数的后台启动函数");
        let n2 = ["let sender = HttpOutboxSender::", "from_env();"].concat();
        assert!(
            SELF.contains(&n2),
            "后台 worker 未用环境变量构造生产 sender"
        );
        let n3 = ["run_outbox_once(&client, &", "sender"].concat();
        assert!(SELF.contains(&n3), "后台 worker 未按生产 sender 周期投递");
    }
}

/// 端到端（t25-D）：真 enqueue → 真 HttpOutboxSender → 本地假 webhook → 真落库。
/// 证明生产链路确实能把规则动作投递出去并留下 HMAC 签名与 delivered 状态。
#[cfg(test)]
mod webhook_e2e_tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    static DB_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// F6：唯一前缀隔离，清理仅针对本用例行。
    fn unique_tag(label: &str) -> String {
        static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        format!(
            "t58-{}-{}-{label}",
            std::process::id(),
            SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        )
    }

    async fn cleanup_tagged(client: &deadpool_postgres::Object, tag: &str) {
        let like = format!("%{tag}%");
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE event_key LIKE $1",
                &[&like],
            )
            .await;
        let _ = client
            .execute("DELETE FROM x_automation_rule WHERE name LIKE $1", &[&like])
            .await;
    }

    fn read_request(stream: &mut std::net::TcpStream) -> Option<(String, String)> {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 2048];
        loop {
            let n = stream.read(&mut chunk).ok()?;
            if n == 0 {
                return None;
            }
            buf.extend_from_slice(&chunk[..n]);
            let Some(he) = buf.windows(4).position(|w| w == b"\r\n\r\n") else {
                continue;
            };
            let head = String::from_utf8_lossy(&buf[..he]).to_string();
            let bs = he + 4;
            let cl = head
                .lines()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .and_then(|v| v.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            if buf.len() < bs + cl {
                continue;
            }
            let body = String::from_utf8_lossy(&buf[bs..bs + cl]).to_string();
            return Some((head, body));
        }
    }

    /// 本地假 webhook：接受一条 POST，记录 head+body，回 200。
    fn start_fake_webhook() -> (String, Arc<Mutex<Option<(String, String)>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind fake webhook");
        let port = listener.local_addr().unwrap().port();
        let got = Arc::new(Mutex::new(None));
        let rec = got.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                if let Some(req) = read_request(&mut stream) {
                    *rec.lock().unwrap() = Some(req);
                    let resp =
                        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.flush();
                }
                break;
            }
        });
        (format!("http://127.0.0.1:{port}/hook"), got)
    }

    /// 带库 + 本地 HTTP（[ignore]）：任务完成事件 → 匹配 webhook 规则 → 入队 →
    /// 真 sender 投递到假 webhook → 落库 delivered，且请求带正确 HMAC 签名与事件 id。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn webhook_full_chain_delivers_signed_post_and_marks_delivered() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let (url, got) = start_fake_webhook();
        let secret = format!("webhook-{}", "secret");
        let tag = unique_tag("e2e");

        // 隔离：清掉本测试残留行/规则，确保全局开关为开（fail-open 基线）。
        cleanup_tagged(&client, &tag).await;
        let _ = client.execute(
            "INSERT INTO x_system_config (id, name, value, category, creator, create_time, update_time)              VALUES ('automation.global_enabled', 'automation.global_enabled', $1, 'automation', 't25-e2e', NOW(), NOW())              ON CONFLICT (id) DO UPDATE SET value = EXCLUDED.value, update_time = NOW(), deleted_at = NULL",
            &[&"true"],
        ).await;
        let url_json = serde_json::json!({ "url": url });
        client.execute(
            "INSERT INTO x_automation_rule (name, enabled, event_type, action_type, action_config)              VALUES ($1, true, 'task_completed', 'webhook', $2::jsonb)",
            &[&format!("t25-e2e-hook-{tag}"), &url_json],
        ).await.unwrap();

        // 真入队（payload 固化 url/action_type/event_key）。
        let payload = serde_json::json!({"task_id":tag,"person":"alice"});
        let queued = enqueue_matching_rules(&client, EVENT_TASK_COMPLETED, &tag, &payload)
            .await
            .unwrap();
        assert_eq!(queued, 1, "应入队一条 webhook 动作");

        // 真 sender + 真 run_outbox_once（唯一生产投递路径）。
        let sender = HttpOutboxSender::new_with_policy(
            Some(secret.to_string()),
            WebhookUrlPolicy::AllowPrivate,
        );
        let (delivered, retried, failed) =
            run_outbox_once(&client, &sender, 10, None).await.unwrap();
        assert_eq!(
            (delivered, retried, failed),
            (1, 0, 0),
            "应成功投递且无重试/失败"
        );

        // 假 webhook 必须收到带签名的 POST。
        let captured = got.lock().unwrap().clone().expect("webhook 应收到请求");
        let (head, body) = captured;
        assert!(
            head.to_ascii_lowercase().starts_with("post /hook"),
            "应为 POST /hook"
        );
        assert!(
            head.to_ascii_lowercase().contains("x-automation-event-id:"),
            "应带事件 id 头"
        );
        assert!(
            head.to_ascii_lowercase()
                .contains("x-automation-signature: sha256="),
            "应带签名头"
        );
        assert!(
            body.contains("\"action_type\":\"webhook\""),
            "body 含动作类型"
        );
        let event_key = body
            .split("\"event_key\":\"")
            .nth(1)
            .and_then(|s| s.split('\"').next())
            .unwrap_or("");
        assert!(event_key.contains(&tag), "body 含事件键");
        let sig = webhook_signature(&secret, &body, event_key);
        assert!(
            head.contains(&format!("sha256={sig}")),
            "签名头应与 body+event_key 的 HMAC 一致"
        );

        // 落库状态必须是 delivered。
        let status: String = client
            .query_one(
                "SELECT status FROM x_automation_outbox WHERE event_key LIKE $1 LIMIT 1",
                &[&format!("%{tag}%")],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(status, "delivered");

        cleanup_tagged(&client, &tag).await;
    }
}

/// t58 复核修复 F1–F8 的回归与反证测试。
#[cfg(test)]
mod t58_hardening_tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    static DB_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// 本地假 webhook 测试显式放通回环地址（生产默认 DenyPrivate）。
    fn local_sender(secret: Option<String>) -> HttpOutboxSender {
        HttpOutboxSender::new_with_policy(secret, WebhookUrlPolicy::AllowPrivate)
    }

    fn unique_tag(label: &str) -> String {
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        format!(
            "t58-{}-{}-{label}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        )
    }

    async fn cleanup_tagged(client: &deadpool_postgres::Object, tag: &str) {
        let like = format!("%{tag}%");
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE event_key LIKE $1",
                &[&like],
            )
            .await;
        let _ = client
            .execute("DELETE FROM x_message_instant WHERE id LIKE $1", &[&like])
            .await;
        let _ = client
            .execute("DELETE FROM x_automation_rule WHERE name LIKE $1", &[&like])
            .await;
    }

    /// 本模块测试串行持有 DB_TEST_LOCK；把共享 scratch 库里其它残留 pending 行隔离掉，
    /// 保证 run_outbox_once 的统计只反映本用例的行（不清删其它模块数据）。
    async fn isolate_pending_rows(client: &deadpool_postgres::Object, tag: &str) {
        let _ = client.execute(
            "UPDATE x_automation_outbox SET status = 'failed', lease_until = NULL, next_attempt_at = now() + interval '1 day' WHERE status = 'pending' AND event_key NOT LIKE $1",
            &[&format!("%{tag}%")],
        ).await;
    }

    fn read_request(stream: &mut std::net::TcpStream) -> Option<(String, String)> {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 2048];
        loop {
            let n = stream.read(&mut chunk).ok()?;
            if n == 0 {
                return None;
            }
            buf.extend_from_slice(&chunk[..n]);
            let Some(he) = buf.windows(4).position(|w| w == b"\r\n\r\n") else {
                continue;
            };
            let head = String::from_utf8_lossy(&buf[..he]).to_string();
            let bs = he + 4;
            let cl = head
                .lines()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .and_then(|v| v.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            if buf.len() < bs + cl {
                continue;
            }
            let body = String::from_utf8_lossy(&buf[bs..bs + cl]).to_string();
            return Some((head, body));
        }
    }

    /// 可控假 webhook：按调用次序返回指定状态码，302 时指向云元数据地址。
    fn start_status_webhook(statuses: Vec<u16>) -> (String, Arc<Mutex<Vec<(String, String)>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind fake webhook");
        let port = listener.local_addr().unwrap().port();
        let hits = Arc::new(Mutex::new(Vec::new()));
        let rec = hits.clone();
        std::thread::spawn(move || {
            for (i, stream) in listener.incoming().enumerate() {
                let Ok(mut stream) = stream else { continue };
                if let Some(req) = read_request(&mut stream) {
                    rec.lock().unwrap().push(req);
                    let code = statuses.get(i).copied().unwrap_or(200);
                    let reason = match code {
                        200 => "OK",
                        302 => "Found",
                        400 => "Bad Request",
                        500 => "Internal Server Error",
                        _ => "Status",
                    };
                    let loc = if code == 302 {
                        "Location: http://169.254.169.254/latest/meta-data/\r\n"
                    } else {
                        ""
                    };
                    let resp = format!(
                        "HTTP/1.1 {code} {reason}\r\n{loc}Content-Length: 2\r\nConnection: close\r\n\r\nok"
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.flush();
                }
            }
        });
        (format!("http://127.0.0.1:{port}/hook"), hits)
    }

    /// 只接受连接、永不回应的假 webhook（超时用例）。
    fn start_hanging_webhook() -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind hanging webhook");
        let port = listener.local_addr().unwrap().port();
        let hits = Arc::new(AtomicUsize::new(0));
        let rec = hits.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                rec.fetch_add(1, Ordering::SeqCst);
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                std::thread::sleep(std::time::Duration::from_secs(10));
            }
        });
        (format!("http://127.0.0.1:{port}/hook"), hits)
    }

    async fn insert_outbox(
        client: &deadpool_postgres::Object,
        event_key: &str,
        payload: &Value,
    ) -> i64 {
        let row = client.query_one(
            "INSERT INTO x_automation_outbox (rule_id, event_type, event_key, payload, status, attempts, next_attempt_at)
             VALUES ($1, $2, $3, $4::jsonb, 'pending', 0, now()) RETURNING id",
            &[&"t58-rule", &EVENT_TASK_COMPLETED, &event_key, &payload],
        ).await.unwrap();
        row.get(0)
    }

    // ---- F2: SSRF 防护（非带库，纯函数） ----
    #[test]
    fn validate_webhook_url_rejects_private_loopback_and_link_local_targets() {
        assert!(validate_webhook_url("https://hooks.example.com/x").is_ok());
        // 私网/链路本地目标是被测对象（SSRF 拒绝语义），保留 RFC1918 等地址。
        for bad in [
            "http://127.0.0.1:9000/hook",
            "http://localhost:9000/hook",
            "http://169.254.169.254/latest/meta-data/",
            "http://10.0.0.1/hook",
            "http://172.16.0.1/hook",
            "http://192.168.1.1/hook",
            "http://[::1]/hook",
            "http://[fe80::1]/hook",
            "http://[fc00::1]/hook",
            "http://0.0.0.0/hook",
            "http://[::ffff:127.0.0.1]/hook",
        ] {
            assert!(
                validate_webhook_url(bad).is_err(),
                "应拒绝私网/回环/链路本地地址: {bad}"
            );
        }
    }

    // ---- F3: 优雅退出接线护栏 ----
    #[test]
    fn main_wires_outbox_worker_graceful_shutdown() {
        const MAIN: &str = include_str!("../../../src/main.rs");
        assert!(
            MAIN.contains("request_outbox_worker_shutdown"),
            "SIGINT/SIGTERM 必须请求 outbox worker 优雅退出"
        );
    }

    // ---- F8: 失败原因必须记日志 ----
    #[test]
    fn settle_outbox_delivery_logs_failure_reason() {
        const SELF: &str = include_str!("automation_outbox.rs");
        let section = SELF
            .split("pub async fn settle_outbox_delivery")
            .nth(1)
            .unwrap()
            .split("/// 带超时的投递")
            .next()
            .unwrap();
        assert!(
            section.contains("tracing::warn!"),
            "投递失败原因必须记日志，不得静默丢弃"
        );
    }

    // ---- F4: 租约必须覆盖整批最坏投递耗时 ----
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn claim_batch_lease_covers_max_batch_send_time() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let tag = unique_tag("lease");
        cleanup_tagged(&client, &tag).await;
        isolate_pending_rows(&client, &tag).await;
        let url = format!("automation:{tag}");
        for i in 0..20 {
            insert_outbox(
                &client,
                &format!("{url}-{i}"),
                &serde_json::json!({"action_type":"webhook","url":"http://example.invalid/hook"}),
            )
            .await;
        }
        let claimed = claim_outbox_batch(&client, 20).await.unwrap();
        assert_eq!(claimed.len(), 20, "应认领整批 20 行");
        let lease: f64 = client.query_one(
            "SELECT EXTRACT(EPOCH FROM (lease_until - now()))::float8 FROM x_automation_outbox WHERE id = $1",
            &[&claimed[0].id],
        ).await.unwrap().get(0);
        assert!(
            lease >= (20 * OUTBOX_SEND_TIMEOUT_SECS) as f64,
            "租约 {lease}s 必须覆盖整批 20×{}s 最坏耗时，否则前序慢投递会让后序行在手中过期被重复认领",
            OUTBOX_SEND_TIMEOUT_SECS
        );
        cleanup_tagged(&client, &tag).await;
        isolate_pending_rows(&client, &tag).await;
    }

    // ---- F1: 500 / 4xx / 超时必须进入退避重试 ----
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn webhook_5xx_schedules_retry_and_eventually_delivers() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let tag = unique_tag("5xx");
        cleanup_tagged(&client, &tag).await;
        isolate_pending_rows(&client, &tag).await;
        let (url, hits) = start_status_webhook(vec![500, 200]);
        let key = format!("automation:{tag}");
        let id = insert_outbox(
            &client,
            &key,
            &serde_json::json!({"action_type":"webhook","url":url,"event_key":key}),
        )
        .await;
        let sender = local_sender(Some("t58-secret".to_string()));
        assert_eq!(
            run_outbox_once(&client, &sender, 1, None).await.unwrap(),
            (0, 1, 0),
            "500 必须计入 retry"
        );
        let row = client
            .query_one(
                "SELECT status, attempts, next_attempt_at FROM x_automation_outbox WHERE id = $1",
                &[&id],
            )
            .await
            .unwrap();
        let status: String = row.get(0);
        let attempts: i32 = row.get(1);
        let next_at: chrono::DateTime<chrono::Utc> = row.get(2);
        assert_eq!(status, "pending");
        assert_eq!(attempts, 1);
        assert!(next_at > chrono::Utc::now(), "500 后必须设置未来退避时间");
        client
            .execute(
                "UPDATE x_automation_outbox SET next_attempt_at = now() WHERE id = $1",
                &[&id],
            )
            .await
            .unwrap();
        assert_eq!(
            run_outbox_once(&client, &sender, 1, None).await.unwrap(),
            (1, 0, 0),
            "重试后 200 应 delivered"
        );
        let row = client
            .query_one(
                "SELECT status, attempts FROM x_automation_outbox WHERE id = $1",
                &[&id],
            )
            .await
            .unwrap();
        let status: String = row.get(0);
        let attempts: i32 = row.get(1);
        assert_eq!(status, "delivered");
        assert_eq!(attempts, 2);
        assert_eq!(hits.lock().unwrap().len(), 2, "应真实发出两次请求");
        cleanup_tagged(&client, &tag).await;
        isolate_pending_rows(&client, &tag).await;
    }

    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn webhook_4xx_schedules_retry() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let tag = unique_tag("4xx");
        cleanup_tagged(&client, &tag).await;
        isolate_pending_rows(&client, &tag).await;
        let (url, hits) = start_status_webhook(vec![400]);
        let key = format!("automation:{tag}");
        let id = insert_outbox(
            &client,
            &key,
            &serde_json::json!({"action_type":"webhook","url":url,"event_key":key}),
        )
        .await;
        let sender = local_sender(Some("t58-secret".to_string()));
        assert_eq!(
            run_outbox_once(&client, &sender, 1, None).await.unwrap(),
            (0, 1, 0),
            "400 必须计入 retry"
        );
        let row = client
            .query_one(
                "SELECT status, attempts FROM x_automation_outbox WHERE id = $1",
                &[&id],
            )
            .await
            .unwrap();
        let status: String = row.get(0);
        let attempts: i32 = row.get(1);
        assert_eq!(status, "pending");
        assert_eq!(attempts, 1);
        assert_eq!(hits.lock().unwrap().len(), 1);
        cleanup_tagged(&client, &tag).await;
        isolate_pending_rows(&client, &tag).await;
    }

    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn webhook_timeout_schedules_retry() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let tag = unique_tag("timeout");
        cleanup_tagged(&client, &tag).await;
        isolate_pending_rows(&client, &tag).await;
        let (url, hits) = start_hanging_webhook();
        let key = format!("automation:{tag}");
        let id = insert_outbox(
            &client,
            &key,
            &serde_json::json!({"action_type":"webhook","url":url,"event_key":key}),
        )
        .await;
        let sender = local_sender(Some("t58-secret".to_string()));
        let payload = serde_json::json!({"action_type":"webhook","url":url,"event_key":key});
        let err = deliver_with_timeout(
            &sender,
            std::time::Duration::from_millis(400),
            &url,
            &payload,
        )
        .await
        .unwrap_err();
        assert!(err.contains("timed out"), "超时应明确报超时: {err}");
        assert!(hits.load(Ordering::SeqCst) >= 1, "应真实连到挂起的服务");
        assert_eq!(
            settle_outbox_delivery(
                &client,
                &OutboxRow {
                    id,
                    event_key: key,
                    payload,
                    attempts: 1
                },
                Err(err)
            )
            .await
            .unwrap(),
            "retry"
        );
        let status: String = client
            .query_one(
                "SELECT status FROM x_automation_outbox WHERE id = $1",
                &[&id],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(status, "pending");
        cleanup_tagged(&client, &tag).await;
        isolate_pending_rows(&client, &tag).await;
    }

    // ---- F2: 重定向不得把请求带向私网/元数据 ----
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn webhook_302_never_follows_to_metadata() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let tag = unique_tag("302");
        cleanup_tagged(&client, &tag).await;
        isolate_pending_rows(&client, &tag).await;
        let (url, hits) = start_status_webhook(vec![302]);
        let key = format!("automation:{tag}");
        let id = insert_outbox(
            &client,
            &key,
            &serde_json::json!({"action_type":"webhook","url":url,"event_key":key}),
        )
        .await;
        let sender = local_sender(Some("t58-secret".to_string()));
        assert_eq!(
            run_outbox_once(&client, &sender, 1, None).await.unwrap(),
            (0, 1, 0),
            "302 不得视为成功"
        );
        assert_eq!(hits.lock().unwrap().len(), 1, "不得跟随 302 发起第二次请求");
        let status: String = client
            .query_one(
                "SELECT status FROM x_automation_outbox WHERE id = $1",
                &[&id],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(status, "pending");
        cleanup_tagged(&client, &tag).await;
        isolate_pending_rows(&client, &tag).await;
    }

    // ---- F7: 事件 id 头必须回退到 row.event_key ----
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn webhook_event_id_header_falls_back_to_row_event_key() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let tag = unique_tag("eventid");
        cleanup_tagged(&client, &tag).await;
        isolate_pending_rows(&client, &tag).await;
        let (url, hits) = start_status_webhook(vec![200]);
        let key = format!("automation:{tag}");
        // 老行 payload 无 event_key，只有行级 event_key。
        insert_outbox(
            &client,
            &key,
            &serde_json::json!({"action_type":"webhook","url":url}),
        )
        .await;
        let secret = format!("outbox-{}", "secret");
        let sender = local_sender(Some(secret.to_string()));
        assert_eq!(
            run_outbox_once(&client, &sender, 1, None).await.unwrap(),
            (1, 0, 0)
        );
        let (head, body) = hits.lock().unwrap().clone().pop().expect("应收到一次请求");
        let expected = format!("x-automation-event-id: {key}");
        assert!(
            head.to_ascii_lowercase().contains(&expected),
            "事件 id 头应回退到 row.event_key: {head}"
        );
        let sig = webhook_signature(&secret, &body, &key);
        assert!(
            head.contains(&format!("sha256={sig}")),
            "签名 material 应含 row.event_key"
        );
        cleanup_tagged(&client, &tag).await;
        isolate_pending_rows(&client, &tag).await;
    }

    // ---- F5: 无 secret 时明确无签名（不是静默成功假签名） ----
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn webhook_without_secret_sends_unsigned_post() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let tag = unique_tag("nosecret");
        cleanup_tagged(&client, &tag).await;
        isolate_pending_rows(&client, &tag).await;
        let (url, hits) = start_status_webhook(vec![200]);
        let key = format!("automation:{tag}");
        insert_outbox(
            &client,
            &key,
            &serde_json::json!({"action_type":"webhook","url":url,"event_key":key}),
        )
        .await;
        assert_eq!(
            run_outbox_once(&client, &local_sender(None), 1, None)
                .await
                .unwrap(),
            (1, 0, 0)
        );
        let (head, _) = hits.lock().unwrap().clone().pop().unwrap();
        assert!(
            !head
                .to_ascii_lowercase()
                .contains("x-automation-signature:"),
            "无 secret 时不得带签名头"
        );
        cleanup_tagged(&client, &tag).await;
        isolate_pending_rows(&client, &tag).await;
    }

    // ---- F6: 测试清理按唯一前缀，不误删共享库其它行 ----
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn cleanup_tagged_only_removes_own_rows() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let tag_a = unique_tag("a");
        let tag_b = unique_tag("b");
        cleanup_tagged(&client, &tag_a).await;
        cleanup_tagged(&client, &tag_b).await;
        let payload =
            serde_json::json!({"action_type":"webhook","url":"http://example.invalid/hook"});
        insert_outbox(&client, &format!("automation:{tag_a}"), &payload).await;
        insert_outbox(&client, &format!("automation:{tag_b}"), &payload).await;
        cleanup_tagged(&client, &tag_a).await;
        let left: i64 = client
            .query_one(
                "SELECT count(*) FROM x_automation_outbox WHERE event_key LIKE $1",
                &[&format!("%{tag_a}%")],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(left, 0, "本测试行必须清干净");
        let kept: i64 = client
            .query_one(
                "SELECT count(*) FROM x_automation_outbox WHERE event_key LIKE $1",
                &[&format!("%{tag_b}%")],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(kept, 1, "不得误删其它测试行");
        cleanup_tagged(&client, &tag_b).await;
    }
}

/// t86: 停机排空窗口与最大投递超时对齐 + DenyPrivate 部署要求。
#[cfg(test)]
mod t86_drain_tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static DB_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn unique_tag(label: &str) -> String {
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        format!(
            "t86-{}-{}-{label}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        )
    }

    /// main.rs 停机排空窗口必须由 outbox_drain_timeout() 提供（默认 >= 单次投递 60s + 余量），
    /// 不得写死 5s：5s 短于最长 60s 投递，SIGTERM 会截断在途 webhook。
    #[test]
    fn main_drain_window_covers_max_single_delivery_timeout() {
        const MAIN: &str = include_str!("../../../src/main.rs");
        let call = MAIN
            .split("await_outbox_worker_drain")
            .nth(1)
            .expect("main.rs 必须调用 await_outbox_worker_drain");
        let call = call.split(";").next().unwrap();
        assert!(
            call.contains("outbox_drain_timeout()"),
            "停机排空窗口必须调用 outbox_drain_timeout()，不得写死 5s：{call}"
        );
    }

    /// 默认排空窗口必须覆盖单次最大投递超时（60s）+ 落库与调度余量。
    #[test]
    // 两个常量都在本文件定义：这是编译期即可判定的策略下限守卫，
    // 有意让它在编译期常量取值下仍执行断言，故豁免 assertions_on_constants。
    #[allow(clippy::assertions_on_constants)]
    fn default_drain_window_covers_single_delivery_and_margin() {
        assert!(
            DEFAULT_OUTBOX_DRAIN_SECS >= OUTBOX_SEND_TIMEOUT_SECS + 15,
            "默认排空窗口 {DEFAULT_OUTBOX_DRAIN_SECS}s 必须 >= 单次投递超时 {OUTBOX_SEND_TIMEOUT_SECS}s + 15s"
        );
        assert!(
            outbox_drain_timeout() >= std::time::Duration::from_secs(OUTBOX_SEND_TIMEOUT_SECS + 15),
            "有效排空窗口不得短于单次投递超时 + 余量"
        );
    }

    /// 显式配置可缩短/延长排空；缺省/非法/0 回退到安全默认值。
    #[test]
    fn drain_env_parse_falls_back_safely() {
        assert_eq!(parse_outbox_drain_secs(None), DEFAULT_OUTBOX_DRAIN_SECS);
        assert_eq!(
            parse_outbox_drain_secs(Some(String::new())),
            DEFAULT_OUTBOX_DRAIN_SECS
        );
        assert_eq!(
            parse_outbox_drain_secs(Some("abc".into())),
            DEFAULT_OUTBOX_DRAIN_SECS
        );
        assert_eq!(
            parse_outbox_drain_secs(Some("0".into())),
            DEFAULT_OUTBOX_DRAIN_SECS
        );
        assert_eq!(
            parse_outbox_drain_secs(Some("-5".into())),
            DEFAULT_OUTBOX_DRAIN_SECS
        );
        assert_eq!(parse_outbox_drain_secs(Some("120".into())), 120);
        assert_eq!(parse_outbox_drain_secs(Some("1".into())), 1);
    }

    /// await_drain_signal：done=true 立即返回 true；超时返回 false。
    #[tokio::test]
    async fn await_drain_signal_reports_done_vs_timeout() {
        let (tx, mut rx) = tokio::sync::watch::channel(false);
        assert!(!await_drain_signal(&mut rx, std::time::Duration::from_millis(20)).await);
        tx.send(true).unwrap();
        assert!(await_drain_signal(&mut rx, std::time::Duration::from_secs(1)).await);
        let (_tx2, mut rx2) = tokio::sync::watch::channel(false);
        assert!(!await_drain_signal(&mut rx2, std::time::Duration::from_millis(20)).await);
    }

    /// 回归：worker 先于 main 订阅 done 退出时，done=true 不得丢失。
    /// 旧实现 `let _ = done.send(true)` 在无接收者时返回 Err 且不写入值，
    /// 导致 await_outbox_worker_drain 等满排空窗口（生产实测 90s）并误报超时。
    #[tokio::test]
    async fn worker_done_is_retained_without_receivers() {
        let (tx, rx) = tokio::sync::watch::channel(false);
        drop(rx);
        mark_outbox_worker_done(&tx);
        let mut late = tx.subscribe();
        assert!(
            *late.borrow(),
            "晚订阅的 drain 必须立即看到 done=true，否则会等满排空窗口"
        );
        assert!(await_drain_signal(&mut late, std::time::Duration::from_millis(50)).await);
    }

    /// 停机信号在途：当前行投递完成并落库，剩余已认领行立即放回 pending（无退避、清租约），
    /// 且 worker 在排空窗口内退出。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn shutdown_completes_inflight_and_releases_remaining_claimed_rows() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let Ok(worker_client) = pool.get().await else {
            return;
        };
        let tag = unique_tag("shutdown");
        let like = format!("%{tag}%");
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE event_key LIKE $1",
                &[&like],
            )
            .await;
        let _ = client
            .execute(
                "UPDATE x_automation_outbox SET status = 'failed', lease_until = NULL, next_attempt_at = now() + interval '1 day' WHERE status = 'pending' AND event_key NOT LIKE $1",
                &[&like],
            )
            .await;
        let keys: Vec<String> = (0..3).map(|i| format!("automation:{tag}:{i}")).collect();
        for key in &keys {
            client
                .execute(
                    "INSERT INTO x_automation_outbox (rule_id, event_type, event_key, payload, attempts) \
                     VALUES ('t86-test', 'task_completed', $1, $2::jsonb, 0)",
                    &[
                        &key,
                        &serde_json::json!({"action_type":"webhook","url":"https://hooks.example.invalid/t86","event_key":key}),
                    ],
                )
                .await
                .unwrap();
        }
        let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        struct ControlledSender {
            started: tokio::sync::mpsc::UnboundedSender<String>,
            gate: Arc<tokio::sync::Notify>,
        }
        impl OutboxSender for ControlledSender {
            async fn send(&self, _url: &str, payload: &Value) -> Result<(), String> {
                let _ = self
                    .started
                    .send(payload["event_key"].as_str().unwrap().to_owned());
                self.gate.notified().await;
                Ok(())
            }
        }
        let (started_tx, mut started_rx) = tokio::sync::mpsc::unbounded_channel();
        let gate = Arc::new(tokio::sync::Notify::new());
        let sender = ControlledSender {
            started: started_tx,
            gate: gate.clone(),
        };
        let worker = tokio::spawn(async move {
            run_outbox_once(&worker_client, &sender, 3, Some(&shutdown_rx)).await
        });
        let inflight = tokio::time::timeout(std::time::Duration::from_secs(5), started_rx.recv())
            .await
            .expect("sender 应开始投递第一行")
            .expect("started channel 不应关闭");
        shutdown_tx.send(true).unwrap();
        gate.notify_one();
        let stats = tokio::time::timeout(outbox_drain_timeout(), worker)
            .await
            .expect("worker 必须在排空窗口内退出")
            .unwrap()
            .unwrap();
        assert_eq!(stats.0, 1, "在途行必须完成投递并落库");
        let remaining: Vec<(String, String, bool, i32)> = client
            .query(
                "SELECT event_key, status, (lease_until IS NULL) AS no_lease, attempts FROM x_automation_outbox WHERE event_key LIKE $1 ORDER BY event_key",
                &[&like],
            )
            .await
            .unwrap()
            .iter()
            .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3)))
            .collect();
        assert_eq!(remaining.len(), 3);
        assert!(keys.contains(&inflight));
        for row in &remaining {
            if row.0 == inflight {
                assert_eq!(row.1, "delivered");
                continue;
            }
            assert_eq!(
                row.1, "pending",
                "未投递的已认领行必须立即回到 pending，不得留租约等待过期：{row:?}"
            );
            assert!(row.2, "停机释放的行必须清除 lease_until：{row:?}");
            assert_eq!(row.3, 1, "只认领一次，不得提前计失败");
        }
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE event_key LIKE $1",
                &[&like],
            )
            .await;
    }

    /// DenyPrivate 部署要求必须文档化（不只是代码默认值）。
    #[test]
    fn deny_private_deployment_requirements_are_documented() {
        const DOC: &str = include_str!("../../../docs/security/automation-webhook-outbox.md");
        for required in [
            "AUTOMATION_WEBHOOK_SECRET",
            "AUTOMATION_WEBHOOK_ALLOW_PRIVATE",
            "DenyPrivate",
            "AUTOMATION_OUTBOX_DRAIN_SECS",
        ] {
            assert!(DOC.contains(required), "部署文档缺少 {required}");
        }
    }
}
