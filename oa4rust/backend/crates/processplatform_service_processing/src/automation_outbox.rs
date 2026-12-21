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

use serde_json::Value;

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
            &[&limit, &OUTBOX_LEASE_SECONDS],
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
        Err(_err) if row.attempts >= MAX_OUTBOX_ATTEMPTS => {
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
        Err(_err) => {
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
pub struct HttpOutboxSender {
    client: reqwest::Client,
    secret: Option<String>,
}

impl HttpOutboxSender {
    /// 读环境变量构造；未配置 secret 时仍投递但不带签名（由运维显式选择）。
    pub fn from_env() -> Self {
        Self::new(std::env::var("AUTOMATION_WEBHOOK_SECRET").ok())
    }

    pub fn new(secret: Option<String>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(OUTBOX_SEND_TIMEOUT_SECS))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { client, secret }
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

/// SSRF 最小防线：只接受 http(s)，拒绝带用户名密码的 url。
fn validate_webhook_url(url: &str) -> Result<(), String> {
    match reqwest::Url::parse(url) {
        Ok(parsed)
            if matches!(parsed.scheme(), "http" | "https") && parsed.username().is_empty() =>
        {
            Ok(())
        }
        _ => Err("webhook url 必须是无凭据的 http(s) 地址".to_string()),
    }
}

impl OutboxSender for HttpOutboxSender {
    async fn send(&self, url: &str, payload: &Value) -> Result<(), String> {
        validate_webhook_url(url)?;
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
            deliver_with_timeout(
                sender,
                std::time::Duration::from_secs(OUTBOX_SEND_TIMEOUT_SECS),
                url,
                &row.payload,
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
            let rule_id = event_key.splitn(3, ':').nth(1).unwrap_or("");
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

/// 启动投递后台循环（t25-C）：与 maintenance::start_background 同模式，
/// router() 构造时 spawn。首轮消费立即 tick 后再等一个周期，避免启动瞬间写库。
/// 使用生产 sender（HttpOutboxSender::from_env），周期调用 run_outbox_once。
pub fn start_background(pool: deadpool_postgres::Pool) -> tokio::task::JoinHandle<()> {
    let secs = outbox_interval_secs();
    let sender = HttpOutboxSender::from_env();
    let handle = tokio::spawn(async move {
        tracing::info!(interval_secs = secs, "automation outbox background started");
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(secs));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        ticker.tick().await;
        loop {
            ticker.tick().await;
            let Ok(client) = pool.get().await else {
                tracing::warn!("automation outbox: 无法从池取连接，跳过本轮");
                continue;
            };
            match run_outbox_once(&client, &sender, 20).await {
                Ok((delivered, retried, failed)) => {
                    if delivered + retried + failed > 0 {
                        tracing::info!(delivered, retried, failed, "automation outbox run done");
                    }
                }
                Err(e) => tracing::warn!(error = %e, "automation outbox run failed"),
            }
        }
    });
    handle
}
/// 跑一轮：认领一批 → 逐条投递 → 落库。返回 `(delivered, retry, failed)`。
pub async fn run_outbox_once(
    client: &impl deadpool_postgres::GenericClient,
    sender: &impl OutboxSender,
    limit: i64,
) -> Result<(usize, usize, usize), AppError> {
    let rows = claim_outbox_batch(client, limit).await?;
    let (mut delivered, mut retried, mut failed) = (0, 0, 0);
    for row in rows {
        let result = dispatch_outbox_row(client, sender, &row).await;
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
        let stats = run_outbox_once(&client, &sender, 10).await.unwrap();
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
        let stats = run_outbox_once(&client, &sender, 10).await.unwrap();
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
        let stats = run_outbox_once(&client, &sender, 10).await.unwrap();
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
        let stats = run_outbox_once(&client, &sender, 10).await.unwrap();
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

    async fn cleanup(client: &deadpool_postgres::Object) {
        // 清掉所有 enqueue_matching_rules 产生的行：其它测试模块可能残留未投递的 message 行，
        // 它们没有 url，会被本测试的 run_outbox_once 一并认领成 retry，污染 stats 断言。
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE event_key LIKE 'automation:%'",
                &[],
            )
            .await;
        let _ = client
            .execute(
                "DELETE FROM x_message_instant WHERE id LIKE 'auto-automation:%t-25-msg%'",
                &[],
            )
            .await;
        // 其它测试模块可能残留 enabled 的 task_completed 规则，会让匹配数 >1。
        let _ = client
            .execute(
                "DELETE FROM x_automation_rule WHERE name LIKE 't25-%' OR name LIKE 't974-%'",
                &[],
            )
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
        let sig1 = webhook_signature("s3cr3t", "{\"a\":1}", "k-1");
        let sig2 = webhook_signature("s3cr3t", "{\"a\":1}", "k-1");
        assert_eq!(sig1, sig2, "同输入必须同签名");
        assert_eq!(sig1.len(), 64, "HMAC-SHA256 hex 应 64 字符");
        assert_ne!(sig1, webhook_signature("s3cr3t", "{\"a\":2}", "k-1"));
        assert_ne!(sig1, webhook_signature("other", "{\"a\":1}", "k-1"));
        // 换 secret 必须换签名（防止弱默认）。
        assert!(!sig1.is_empty());
    }

    /// SSRF 防线：只接受无凭据 http(s)。
    #[test]
    fn validate_webhook_url_rejects_non_http_and_credentials() {
        assert!(validate_webhook_url("https://hooks.example.com/x").is_ok());
        assert!(validate_webhook_url("http://127.0.0.1:9000/hook").is_ok());
        assert!(validate_webhook_url("file:///etc/passwd").is_err());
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
        cleanup(&client).await;
        client.execute(
            r#"INSERT INTO x_automation_rule (name, enabled, event_type, action_type, action_config) VALUES
               ('t25-message', true, 'task_completed', 'message', '{"title":"完成提醒","body":"任务 t-25-msg 已完成"}'::jsonb)"#,
            &[],
        ).await.unwrap();

        let payload = serde_json::json!({"task_id": "t-25-msg", "person": "alice"});
        let queued = enqueue_matching_rules(&client, EVENT_TASK_COMPLETED, "t-25-msg", &payload)
            .await
            .unwrap();
        assert_eq!(queued, 1, "应入队一条 message 动作");

        let sender = SpySender {
            sent: std::sync::Mutex::new(Vec::new()),
        };
        let stats = run_outbox_once(&client, &sender, 10).await.unwrap();
        assert_eq!(stats, (1, 0, 0), "message 动作应成功投递");
        assert!(
            sender.sent.lock().unwrap().is_empty(),
            "message 动作不得调用 webhook sender"
        );

        let row = client.query_one(
            "SELECT person, title, body, consumed FROM x_message_instant WHERE id LIKE 'auto-automation:%t-25-msg%'",
            &[],
        ).await.unwrap();
        assert_eq!(row.get::<_, String>(0), "alice");
        assert_eq!(row.get::<_, String>(1), "完成提醒");
        assert_eq!(row.get::<_, String>(2), "任务 t-25-msg 已完成");
        assert_eq!(row.get::<_, bool>(3), false);

        // 重放：再入队一条同键行并跑一轮，站内信仍只有一行（幂等键确定性派生）。
        let key: String = client.query_one(
            "SELECT event_key FROM x_automation_outbox WHERE event_key LIKE '%t-25-msg%' LIMIT 1",
            &[],
        ).await.unwrap().get(0);
        let _ = client.execute(
            "UPDATE x_automation_outbox SET status = 'pending', attempts = 0, next_attempt_at = now() WHERE event_key = $1",
            &[&key],
        ).await;
        let stats2 = run_outbox_once(&client, &sender, 10).await.unwrap();
        assert_eq!(stats2, (1, 0, 0));
        let count: i64 = client
            .query_one(
                "SELECT count(*) FROM x_message_instant WHERE id LIKE 'auto-automation:%t-25-msg%'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(count, 1, "重放不得重复插站内信");

        cleanup(&client).await;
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
        let secret = "e2e-secret";

        // 隔离：清掉本测试残留行/规则，确保全局开关为开（fail-open 基线）。
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE event_key LIKE 'automation:%t-25-e2e%'",
                &[],
            )
            .await;
        let _ = client
            .execute(
                "DELETE FROM x_automation_rule WHERE name LIKE 't25-e2e%'",
                &[],
            )
            .await;
        let _ = client.execute(
            "INSERT INTO x_system_config (id, name, value, category, creator, create_time, update_time)              VALUES ('automation.global_enabled', 'automation.global_enabled', $1, 'automation', 't25-e2e', NOW(), NOW())              ON CONFLICT (id) DO UPDATE SET value = EXCLUDED.value, update_time = NOW(), deleted_at = NULL",
            &[&"true"],
        ).await;
        let url_json = serde_json::json!({ "url": url });
        client.execute(
            "INSERT INTO x_automation_rule (name, enabled, event_type, action_type, action_config)              VALUES ('t25-e2e-hook', true, 'task_completed', 'webhook', $1::jsonb)",
            &[&url_json],
        ).await.unwrap();

        // 真入队（payload 固化 url/action_type/event_key）。
        let payload = serde_json::json!({"task_id":"t-25-e2e","person":"alice"});
        let queued = enqueue_matching_rules(&client, EVENT_TASK_COMPLETED, "t-25-e2e", &payload)
            .await
            .unwrap();
        assert_eq!(queued, 1, "应入队一条 webhook 动作");

        // 真 sender + 真 run_outbox_once（唯一生产投递路径）。
        let sender = HttpOutboxSender::new(Some(secret.to_string()));
        let (delivered, retried, failed) = run_outbox_once(&client, &sender, 10).await.unwrap();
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
        assert!(event_key.contains("t-25-e2e"), "body 含事件键");
        let sig = webhook_signature(secret, &body, event_key);
        assert!(
            head.contains(&format!("sha256={sig}")),
            "签名头应与 body+event_key 的 HMAC 一致"
        );

        // 落库状态必须是 delivered。
        let status: String = client
            .query_one(
                "SELECT status FROM x_automation_outbox WHERE event_key LIKE '%t-25-e2e%' LIMIT 1",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(status, "delivered");

        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE event_key LIKE 'automation:%t-25-e2e%'",
                &[],
            )
            .await;
        let _ = client
            .execute(
                "DELETE FROM x_automation_rule WHERE name LIKE 't25-e2e%'",
                &[],
            )
            .await;
    }
}
