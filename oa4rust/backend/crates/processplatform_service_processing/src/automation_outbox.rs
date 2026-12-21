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

/// 跑一轮：认领一批 → 逐条投递 → 落库。返回 `(delivered, retry, failed)`。
pub async fn run_outbox_once(
    client: &impl deadpool_postgres::GenericClient,
    sender: &impl OutboxSender,
    limit: i64,
) -> Result<(usize, usize, usize), AppError> {
    let rows = claim_outbox_batch(client, limit).await?;
    let (mut delivered, mut retried, mut failed) = (0, 0, 0);
    for row in rows {
        let result = match outbox_target(&row.payload) {
            Some(url) if !url.is_empty() => {
                deliver_with_timeout(
                    sender,
                    std::time::Duration::from_secs(OUTBOX_SEND_TIMEOUT_SECS),
                    url,
                    &row.payload,
                )
                .await
            }
            _ => Err("payload 缺少投递地址 url".to_string()),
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

    static DB_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// 直接以 SQL 设置全局开关（不依赖被测 helper，便于 RED 先行）。
    async fn set_flag(client: &deadpool_postgres::Object, enabled: bool) {
        let value = if enabled { "true" } else { "false" };
        client
            .execute(
                "INSERT INTO x_system_config (id, name, value, category, creator, create_time, update_time) \
                 VALUES ('automation.global_enabled', 'automation.global_enabled', $1, 'automation', 't21-test', NOW(), NOW()) \
                 ON CONFLICT (id) DO UPDATE SET value = EXCLUDED.value, update_time = NOW(), deleted_at = NULL",
                &[&value],
            )
            .await
            .unwrap();
    }

    async fn cleanup(client: &deadpool_postgres::Object) {
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE rule_id LIKE 't21-%'",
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
        cleanup(&client).await;
        client
            .execute(
                "INSERT INTO x_automation_rule (name, enabled, event_type, action_type) VALUES \
                 ('t21-on', true, 'task_completed', 'message'), \
                 ('t21-off', false, 'task_completed', 'message')",
                &[],
            )
            .await
            .unwrap();

        // 关闭 → 零入队
        set_flag(&client, false).await;
        let blocked = enqueue_matching_rules(
            &client,
            EVENT_TASK_COMPLETED,
            "t21-blocked",
            &serde_json::json!({"task_id":"t21-blocked"}),
        )
        .await
        .unwrap();
        assert_eq!(blocked, 0, "全局关闭时不得为新事件入队");

        // 打开 → 恢复，且只匹配 enabled 的规则（per-rule 语义不变）
        set_flag(&client, true).await;
        let resumed = enqueue_matching_rules(
            &client,
            EVENT_TASK_COMPLETED,
            "t21-resumed",
            &serde_json::json!({"task_id":"t21-resumed"}),
        )
        .await
        .unwrap();
        assert_eq!(resumed, 1, "打开后应恢复入队，且只匹配 enabled 的那一条");

        cleanup(&client).await;
    }

    /// 带库（[ignore]）：并发下无绕过 —— 关闭时多个并发 enqueue 均不入队。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn global_switch_no_bypass_under_concurrency() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        cleanup(&client).await;
        client
            .execute(
                "INSERT INTO x_automation_rule (name, enabled, event_type, action_type) \
                 VALUES ('t21-concurrent', true, 'task_completed', 'message')",
                &[],
            )
            .await
            .unwrap();
        set_flag(&client, false).await;
        let p1 = serde_json::json!({});
        let p2 = serde_json::json!({});
        let p3 = serde_json::json!({});
        let results = tokio::join!(
            enqueue_matching_rules(&client, EVENT_TASK_COMPLETED, "t21-c1", &p1),
            enqueue_matching_rules(&client, EVENT_TASK_COMPLETED, "t21-c2", &p2),
            enqueue_matching_rules(&client, EVENT_TASK_COMPLETED, "t21-c3", &p3),
        );
        assert_eq!(results.0.as_ref().unwrap(), &0);
        assert_eq!(results.1.as_ref().unwrap(), &0);
        assert_eq!(results.2.as_ref().unwrap(), &0);
        let count: i64 = client
            .query_one(
                "SELECT count(*) FROM x_automation_outbox WHERE rule_id LIKE 't21-%'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(count, 0, "并发下也不得有任一事件绕过门控");
        cleanup(&client).await;
    }

    /// 带库（[ignore]）：helper 写入携带 actor（审计）且读回一致；缺失配置默认开。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn helper_write_read_and_audit_actor() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        cleanup(&client).await;
        // 缺失配置行 → 默认开
        let _ = client
            .execute(
                "DELETE FROM x_system_config WHERE id = 'automation.global_enabled'",
                &[],
            )
            .await;
        assert!(
            crate::approval_automation::automation_globally_enabled(&client)
                .await
                .unwrap()
        );
        // 写入关闭 + actor，读回一致，creator 落库
        crate::approval_automation::set_automation_global_enabled(
            &client,
            false,
            "t21-audit-actor",
        )
        .await
        .unwrap();
        assert!(
            !crate::approval_automation::automation_globally_enabled(&client)
                .await
                .unwrap()
        );
        let creator: String = client
            .query_one(
                "SELECT creator FROM x_system_config WHERE id = 'automation.global_enabled'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(creator, "t21-audit-actor", "actor 必须落库以支持审计追溯");
        cleanup(&client).await;
    }

    /// 带库（[ignore]）：持久化 —— 新连接读到关闭态（模拟进程重启后状态保持）。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn global_switch_state_survives_new_connection() {
        let _guard = DB_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        cleanup(&client).await;
        set_flag(&client, false).await;
        drop(client);
        // 全新连接 = 进程重启后的读路径；状态必须仍在库里。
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
        cleanup(&fresh).await;
    }
}
