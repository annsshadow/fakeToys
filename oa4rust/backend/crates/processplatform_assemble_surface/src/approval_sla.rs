// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 审批超时提醒的最小切片（t383）。
//!
//! 只做三件事：
//! 1. **可注入时钟**的纯判定 [`approval_overdue`]（函数内部不取 `now()`）；
//! 2. 稳定的幂等键 [`approval_overdue_key`]（`(task_id, sla_deadline)`）；
//! 3. 只读 admin 出口 [`approval_overdue_list`]（`u2_require_admin`，非匿名）。
//!
//! 不做完整规则引擎、不发任何通知（本仓现有的通知通道是 `realtime` 的 WebSocket，
//! 本切片只产出「待提醒事件列表」，后续接入见 note）。

use chrono::{DateTime, Duration, Utc};

use super::*;

/// 默认 SLA：24 小时。判定函数不内嵌它，调用方显式传入。
pub const DEFAULT_APPROVAL_SLA_HOURS: i64 = 24;

/// 待判定的一条任务。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalTaskInput {
    /// 任务 id（x_task.id）。
    pub task_id: String,
    /// 进入当前节点的时间（x_task.start_time；缺失时调用方回退 create_time）。
    pub arrived_at: DateTime<Utc>,
}

/// 一条超时结果。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalOverdue {
    pub task_id: String,
    pub arrived_at: DateTime<Utc>,
    pub deadline: DateTime<Utc>,
    /// 幂等键：同一任务同一超时窗口稳定不变。
    pub idempotency_key: String,
}

/// 幂等键 = `approval-overdue:<task_id>:<deadline 的 unix 秒>`。
///
/// 为什么用绝对 deadline 而不是业务日（Asia/Shanghai）：
/// 业务日在 00:00 翻页，若 SLA 截止落在日界附近，同一个超时窗口会被拆成两个业务日、
/// 产出两个键 → 提醒重复。deadline 由 `arrived_at + sla` 唯一决定，跨日界不变；
/// 任务被重新指派/重开（arrived_at 变）时 deadline 变，键也随之变（新窗口）。
pub fn approval_overdue_key(task_id: &str, deadline: DateTime<Utc>) -> String {
    format!("approval-overdue:{}:{}", task_id, deadline.timestamp())
}

/// 判定超时：`now > deadline` 才算；**恰好等于 SLA 不算超时**（`now == deadline`）。
///
/// 结果按 `(task_id, deadline)` 排序；同一 `task_id + deadline` 只产出一条
/// （重复输入不会重复计数）。
pub fn approval_overdue(
    now: DateTime<Utc>,
    sla: Duration,
    tasks: &[ApprovalTaskInput],
) -> Vec<ApprovalOverdue> {
    let mut out: Vec<ApprovalOverdue> = Vec::new();
    for task in tasks {
        let deadline = task.arrived_at + sla;
        if now <= deadline {
            continue; // 含「恰好 SLA」：未超时
        }
        let idempotency_key = approval_overdue_key(&task.task_id, deadline);
        if out
            .iter()
            .any(|item| item.idempotency_key == idempotency_key)
        {
            continue;
        }
        out.push(ApprovalOverdue {
            task_id: task.task_id.clone(),
            arrived_at: task.arrived_at,
            deadline,
            idempotency_key,
        });
    }
    out.sort_by(|a, b| a.task_id.cmp(&b.task_id).then(a.deadline.cmp(&b.deadline)));
    out
}

/// 只读 admin 出口：列出当前待办任务的超时提醒事件。
///
/// 鉴权沿用本 crate 既有模式：会话（`u4_require_session`）+ `u2_require_admin`
/// （与 attachment/snap/serialnumber 的后台读一致），**不是匿名端点**。
/// 判据用 `COALESCE(start_time, create_time)`：优先「进入当前节点时间」，
/// 缺失才回退「任务行创建时间」。
#[allow(non_snake_case)]
pub async fn approval_overdue_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    u2_require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT t.id, COALESCE(t.start_time, t.create_time) AS arrived_at \
             FROM x_task t WHERE t.deleted_at IS NULL \
             AND t.task_status IN ('active','pending','processing') \
             AND COALESCE(t.start_time, t.create_time) IS NOT NULL \
             ORDER BY arrived_at",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let tasks: Vec<ApprovalTaskInput> = rows
        .iter()
        .filter_map(|row| {
            // 可空列一律 Option 读（DDL 两列都可空）；COALESCE 已保证非空。
            let arrived_at: Option<chrono::NaiveDateTime> = row.get("arrived_at");
            Some(ApprovalTaskInput {
                task_id: row.get("id"),
                arrived_at: arrived_at?.and_utc(),
            })
        })
        .collect();
    let sla = Duration::hours(DEFAULT_APPROVAL_SLA_HOURS);
    let now = Utc::now(); // 时钟只在边界取一次；判定函数不内嵌 now()
    Ok(Json(ActionResult::success(Value::Array(
        approval_overdue(now, sla, &tasks)
            .into_iter()
            .map(|item| serde_json::to_value(item).unwrap_or(Value::Null))
            .collect(),
    ))))
}

#[cfg(test)]
mod approval_overdue_tests {
    use super::*;
    use chrono::TimeZone;

    fn at(hour: i64, minute: i64, second: i64) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 1, hour as u32, minute as u32, second as u32)
            .unwrap()
    }

    fn task(id: &str, arrived: DateTime<Utc>) -> ApprovalTaskInput {
        ApprovalTaskInput {
            task_id: id.to_string(),
            arrived_at: arrived,
        }
    }

    /// 三态：未超时 / 恰好 SLA / 超 1 秒。
    #[test]
    fn approval_overdue_three_state_boundaries() {
        let arrived = at(0, 0, 0);
        let sla = Duration::hours(24);
        let tasks = [task("t-1", arrived)];

        let before = approval_overdue(at(23, 59, 59), sla, &tasks);
        assert!(before.is_empty(), "未到 SLA 不应超时：{before:?}");

        let exactly = approval_overdue(at(0, 0, 0) + Duration::hours(24), sla, &tasks);
        assert!(exactly.is_empty(), "恰好等于 SLA 不算超时：{exactly:?}");

        let after = approval_overdue(
            at(0, 0, 0) + Duration::hours(24) + Duration::seconds(1),
            sla,
            &tasks,
        );
        assert_eq!(after.len(), 1, "超过 SLA 1 秒必须超时");
        assert_eq!(after[0].task_id, "t-1");
        assert_eq!(after[0].deadline, arrived + sla);
    }

    /// 同一任务同一窗口重复调用（及重复输入）产出同一个键、不重复计数。
    #[test]
    fn approval_overdue_idempotency_key_is_stable() {
        let arrived = at(3, 0, 0);
        let now = arrived + Duration::hours(30);
        let sla = Duration::hours(24);
        let tasks = [task("t-2", arrived), task("t-2", arrived)];

        let first = approval_overdue(now, sla, &tasks);
        let second = approval_overdue(now, sla, &tasks);
        assert_eq!(first.len(), 1, "重复输入不得重复计数");
        assert_eq!(first[0].idempotency_key, second[0].idempotency_key);
        assert_eq!(
            first[0].idempotency_key,
            approval_overdue_key("t-2", arrived + sla),
            "键必须是 (task_id, deadline)"
        );
        // 窗口变了（重新指派）→ 键必须变。
        assert_ne!(
            first[0].idempotency_key,
            approval_overdue_key("t-2", arrived + sla + Duration::hours(1))
        );
    }

    /// 多任务按 task_id 稳定排序（输出可复现）。
    #[test]
    fn approval_overdue_sorted_by_task_id() {
        let arrived = at(0, 0, 0);
        let now = arrived + Duration::hours(25);
        let items = approval_overdue(
            now,
            Duration::hours(24),
            &[task("b", arrived), task("a", arrived)],
        );
        assert_eq!(
            items.iter().map(|i| i.task_id.as_str()).collect::<Vec<_>>(),
            vec!["a", "b"]
        );
    }
}
