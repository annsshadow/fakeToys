// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 审批事件自动化的最小后端切片（t388）。
//!
//! 只做四件事，不做外部 webhook（避开 SSRF / 凭据外泄）：
//! 1. **规则表**：事件类型 → 动作。首个事件 `task_completed`，首个动作「站内信」。
//!    选型：静态配置表（[`AUTOMATION_RULES`]），不建数据库表——本任务 In scope 只有
//!    本 crate 的 `src/`，没有 migrations；规则要持久化时再单独做迁移。
//! 2. **恰好一次**：动作 id 由幂等键确定性派生，投递用 `INSERT ... ON CONFLICT (id)
//!    DO NOTHING`；事件重放两次只落一条。
//! 3. **可注入时钟**：超时提醒的判定函数只接受 `now` 参数，内部不取时钟；
//!    「恰好到点」的语义显式钉死并测试。
//! 4. **管理出口**：只读规则列表 + 进程内开关，挂 admin 门。

use chrono::{DateTime, Duration, Utc};

use super::*;

/// 事件类型：任务完成（任务完成 hub 在 lib.rs 的 `task_completed` 投影入口附近）。
pub const EVENT_TASK_COMPLETED: &str = "task_completed";

/// 动作类型。首个切片只有站内信。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AutomationActionKind {
    InAppMessage,
}

/// 一条规则：事件类型 → 动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutomationRule {
    pub id: &'static str,
    pub event: &'static str,
    pub action: AutomationActionKind,
}

/// 规则表（配置型，见模块文档的选型说明）。
pub const AUTOMATION_RULES: &[AutomationRule] = &[AutomationRule {
    id: "task-completed-inapp",
    event: EVENT_TASK_COMPLETED,
    action: AutomationActionKind::InAppMessage,
}];

/// 全局自动化开关：持久化在 `x_system_config`（键 `automation.global_enabled`）。
///
/// 语义（t21，用户批准的真 kill switch）：关闭时 worker 不再为新事件匹配/入队自动化
/// 规则；只影响新入队，不取消在途；per-rule `enabled` 仍各自生效。门控收口在
/// [`crate::automation_outbox::enqueue_matching_rules`] 入口，读写都经数据库，
/// 进程重启后状态保持（无库时默认开，与历史 AtomicBool 默认一致）。
pub const AUTOMATION_GLOBAL_KEY: &str = "automation.global_enabled";

/// 容错解析持久化开关值（t41 F5）：trim + 小写后 `true|1|yes|on` 视为开，其余视为关。
/// 配置值可能被历史数据或通用配置端点写成 `"1"` / `" TRUE "` 等，不再只认字面 `"true"`。
fn parse_switch_value(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "true" | "1" | "yes" | "on"
    )
}

/// 读取全局开关。缺少配置行时默认开（fail-open，保持历史行为）。
///
/// 门控读加 `FOR SHARE`（t41 F1）：与关闭方未提交的 `UPDATE` 行排他锁冲突，
/// `READ COMMITTED` 下会阻塞到对方提交并按 EvalPlanQual 重读到最新值，
/// 避免跨连接读到旧值绕过 kill switch。FOR SHARE 之间不互斥，不阻塞并发门控读。
/// DB 不可读时返回 Err 由调用方 enqueue 失败关闭（fail-closed）：运维已明确关闭
/// 自动化时，DB 故障不能变成“偷偷继续入队”。
pub async fn automation_globally_enabled(
    client: &impl deadpool_postgres::GenericClient,
) -> Result<bool, AppError> {
    let row = client
        .query_opt(
            "SELECT value FROM x_system_config WHERE id = $1 AND deleted_at IS NULL FOR SHARE",
            &[&AUTOMATION_GLOBAL_KEY],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(match row {
        Some(r) => parse_switch_value(&r.get::<_, Option<String>>("value").unwrap_or_default()),
        None => true,
    })
}

/// 写入全局开关（upsert）+ 持久化审计日志。返回写入后的值。
///
/// 每次翻转都在 `x_cms_log` 落一行审计（operation_type=`automation.global_switch`），
/// 记录 actor / from / to（t41 F4）：只更新 `creator` 会丢历史，删除日志应可被检出。
pub async fn set_automation_global_enabled(
    client: &impl deadpool_postgres::GenericClient,
    enabled: bool,
    actor: &str,
) -> Result<bool, AppError> {
    let value = if enabled { "true" } else { "false" };
    let old_value: Option<String> = client
        .query_opt(
            "SELECT value FROM x_system_config WHERE id = $1 AND deleted_at IS NULL",
            &[&AUTOMATION_GLOBAL_KEY],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .map(|r| r.get::<_, Option<String>>("value").unwrap_or_default());
    let from = old_value.unwrap_or_else(|| "true".to_string());

    client
        .execute(
            "INSERT INTO x_system_config (id, name, value, category, creator, create_time, update_time) \
             VALUES ($1, $1, $2, 'automation', $3, NOW(), NOW()) \
             ON CONFLICT (id) DO UPDATE SET value = EXCLUDED.value, \
             creator = EXCLUDED.creator, update_time = NOW(), deleted_at = NULL",
            &[&AUTOMATION_GLOBAL_KEY, &value, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let detail = serde_json::json!({
        "actor": actor,
        "from": from,
        "to": value,
        "key": AUTOMATION_GLOBAL_KEY,
    });
    client
        .execute(
            "INSERT INTO x_cms_log (id, person_id, operation_type, operation_detail, create_time) \
             VALUES ($1, $2, 'automation.global_switch', $3, NOW())",
            &[
                &uuid::Uuid::new_v4().simple().to_string(),
                &actor,
                &detail.to_string(),
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    tracing::info!(
        actor = %actor,
        enabled = enabled,
        config_key = AUTOMATION_GLOBAL_KEY,
        "automation global switch changed"
    );
    Ok(enabled)
}

/// 一个待处理事件。`occurred_at` **不**进幂等键：重放时间不同也算同一事件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationEvent {
    pub event_type: String,
    pub task_id: String,
    /// 动作目标：任务负责人（person unique id）。
    pub person: String,
    pub occurred_at: DateTime<Utc>,
}

/// 规划出的一条动作。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedAction {
    pub rule_id: String,
    pub kind: AutomationActionKind,
    pub target: String,
    /// 站内信行 id（= 幂等键的确定性派生），投递时用它做 ON CONFLICT。
    pub message_id: String,
    pub idempotency_key: String,
    pub title: String,
    pub body: String,
}

/// 拒绝原因：目标越界/越权或动作不支持时**明确报错**，不静默成功。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutomationError {
    EmptyTarget,
    InvalidTarget(String),
    PrivilegedTarget(String),
    UnsupportedAction(String),
}

impl std::fmt::Display for AutomationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyTarget => write!(f, "动作目标为空"),
            Self::InvalidTarget(t) => write!(f, "动作目标越界（非法 person 标识）：{t}"),
            Self::PrivilegedTarget(t) => write!(f, "规则越权：不允许向特权目标 {t} 发消息"),
            Self::UnsupportedAction(a) => write!(f, "不支持的动作：{a}"),
        }
    }
}

impl std::error::Error for AutomationError {}

/// 目标校验：非空、只允许 person 标识字符集、不能是通配或系统保留目标。
///
/// 「越界/越权要拒绝并留痕」：本 crate 没有审计设施，故按任务允许的兜底
/// **返回明确错误**（`AutomationError`），由调用方记 tracing 日志，绝不静默成功。
pub fn validate_target(target: &str) -> Result<(), AutomationError> {
    let t = target.trim();
    if t.is_empty() {
        return Err(AutomationError::EmptyTarget);
    }
    if matches!(t, "*" | "all" | "everyone")
        || t.starts_with("role:")
        || t.starts_with("system:")
        || t.starts_with("admin:")
    {
        return Err(AutomationError::PrivilegedTarget(t.to_string()));
    }
    let ok = t.len() <= 64
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '@'));
    if !ok {
        return Err(AutomationError::InvalidTarget(t.to_string()));
    }
    Ok(())
}

/// 幂等键：`automation:<rule_id>:<event_type>:<task_id>`。
///
/// 与 t383 的 `approval-overdue:<task_id>:<deadline>` 同一模式：由稳定的业务身份
/// 拼成，**不含时间戳**；同一事件重放多少次都是同一个键。
pub fn automation_key(rule_id: &str, event: &AutomationEvent) -> String {
    format!(
        "automation:{}:{}:{}",
        rule_id, event.event_type, event.task_id
    )
}

/// 由幂等键确定性派生站内信 id（不用随机 UUID，否则重放会插第二行）。
pub fn message_id_for(key: &str) -> String {
    format!("auto-{key}")
}

/// 规划动作（纯函数）：规则表里匹配事件类型的规则各生成一条动作。
pub fn plan_actions(
    event: &AutomationEvent,
    rules: &[AutomationRule],
) -> Result<Vec<PlannedAction>, AutomationError> {
    let mut out = Vec::new();
    for rule in rules {
        if rule.event != event.event_type {
            continue;
        }
        match rule.action {
            AutomationActionKind::InAppMessage => {
                validate_target(&event.person)?;
                let key = automation_key(rule.id, event);
                out.push(PlannedAction {
                    rule_id: rule.id.to_string(),
                    kind: rule.action,
                    target: event.person.trim().to_string(),
                    message_id: message_id_for(&key),
                    idempotency_key: key,
                    title: "审批任务已完成".to_string(),
                    body: format!("任务 {} 已完成", event.task_id),
                });
            }
        }
    }
    Ok(out)
}

/// 内存投递口（测试用）：按 message_id 去重，返回**新投递**条数。
#[derive(Debug, Default)]
pub struct MemorySink {
    delivered: std::collections::HashSet<String>,
}

impl MemorySink {
    pub fn deliver(&mut self, actions: &[PlannedAction]) -> usize {
        let mut newly = 0;
        for action in actions {
            if self.delivered.insert(action.message_id.clone()) {
                newly += 1;
            }
        }
        newly
    }

    pub fn len(&self) -> usize {
        self.delivered.len()
    }

    pub fn is_empty(&self) -> bool {
        self.delivered.is_empty()
    }
}

/// 待审批任务（超时提醒的输入）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingApproval {
    pub task_id: String,
    pub person: String,
    /// 进入当前节点的时间（x_task.start_time，缺失回退 create_time）。
    pub arrived_at: DateTime<Utc>,
}

/// 超时提醒：`now > deadline` 才提醒；**恰好到点（now == deadline）不提醒**。
///
/// 每个任务每个 SLA 窗口**只提醒一次**：键 = `(task_id, deadline)`（与 t383 同模式）。
/// 因此时钟从 deadline+1s 推进到 deadline+1h、再推进到 +25h，都不会重复提醒；
/// 任务被重新指派（arrived_at 变）才会换新键。
pub fn plan_timeout_reminders(
    now: DateTime<Utc>,
    sla: Duration,
    tasks: &[PendingApproval],
) -> Result<Vec<PlannedAction>, AutomationError> {
    let mut out = Vec::new();
    for task in tasks {
        let deadline = task.arrived_at + sla;
        if now <= deadline {
            continue; // 含「恰好到点」
        }
        validate_target(&task.person)?;
        let key = format!("approval-timeout:{}:{}", task.task_id, deadline.timestamp());
        out.push(PlannedAction {
            rule_id: "approval-timeout-inapp".to_string(),
            kind: AutomationActionKind::InAppMessage,
            target: task.person.trim().to_string(),
            message_id: message_id_for(&key),
            idempotency_key: key,
            title: "审批任务已超时".to_string(),
            body: format!("任务 {} 已超过 SLA", task.task_id),
        });
    }
    out.sort_by(|a, b| a.idempotency_key.cmp(&b.idempotency_key));
    Ok(out)
}

/// 把规划出的动作写进站内信表（`x_message_instant`，与 message_assemble_communicate
/// 的既有原语同一张表）。`ON CONFLICT (id) DO NOTHING` 是「恰好一次」的落点：
/// 返回真正新插入的条数，重放时为 0。
pub async fn deliver_in_app_messages(
    client: &impl deadpool_postgres::GenericClient,
    actions: &[PlannedAction],
) -> Result<usize, AppError> {
    let mut delivered = 0usize;
    for action in actions {
        if action.kind != AutomationActionKind::InAppMessage {
            return Err(AppError::Forbidden);
        }
        let inserted = client
            .execute(
                "INSERT INTO x_message_instant (id, body, type, person, title, consumed, create_time) \
                 VALUES ($1, $2, 'automation', $3, $4, false, NOW()) \
                 ON CONFLICT (id) DO NOTHING",
                &[
                    &action.message_id,
                    &action.body,
                    &action.target,
                    &action.title,
                ],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        delivered += inserted as usize;
    }
    Ok(delivered)
}

/// 管理出口：规则列表（读数据库 x_automation_rule，t986）。
///
/// 可选 query：`enabled=true` 只看启用规则；`limit`（1..=200，默认 50）/ `offset`。
/// JSON 键保持 {enabled, rules}；每条规则含 id/name/enabled/event/action/action_config
/// （event/action 对应旧的 event_type/action_type 键名，另新增 name/enabled）。
#[allow(non_snake_case)]
pub async fn automation_rules_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Query(query): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    if !shared::middleware::is_admin(&pool, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let enabled_only = query.get("enabled").map(String::as_str) == Some("true");
    let limit = query
        .get("limit")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(50)
        .clamp(1, 200);
    let offset = query
        .get("offset")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0)
        .max(0);
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, enabled, event_type, action_type, action_config \
             FROM x_automation_rule \
             WHERE ($1::bool IS FALSE OR enabled = true) \
             ORDER BY id LIMIT $2 OFFSET $3",
            &[&enabled_only, &limit, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let rules: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::Number(row.get::<_, i64>("id").into()),
                ),
                ("name".to_string(), Value::String(row.get("name"))),
                ("enabled".to_string(), Value::Bool(row.get("enabled"))),
                ("event".to_string(), Value::String(row.get("event_type"))),
                ("action".to_string(), Value::String(row.get("action_type"))),
                ("action_config".to_string(), row.get("action_config")),
            ]))
        })
        .collect();
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            // 全局开关：从库读取真实值（t21），worker 与展示共用同一份持久化状态。
            (
                "enabled".to_string(),
                Value::Bool(automation_globally_enabled(&client).await?),
            ),
            ("rules".to_string(), Value::Array(rules)),
        ]),
    ))))
}

/// 管理出口：全局开关（持久化到 x_system_config，t21，带审计日志）。
#[allow(non_snake_case)]
pub async fn automation_enabled_set(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    if !shared::middleware::is_admin(&pool, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let enabled = body
        .get("enabled")
        .and_then(Value::as_bool)
        .ok_or_else(|| AppError::BadRequest("enabled 必须是布尔值".to_string()))?;
    let client = shared::db::acquire(&pool).await?;
    set_automation_global_enabled(&client, enabled, &session.person_unique).await?;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("enabled".to_string(), Value::Bool(enabled))]),
    ))))
}

// ── 管理出口：规则写接口（t984）───────────────────────────────────────────────

/// 允许的事件类型（当前只有 task_completed）。
pub const ALLOWED_EVENT_TYPES: &[&str] = &[EVENT_TASK_COMPLETED];
/// 站内信消息的长度上限（字符数）。
pub const MAX_MESSAGE_TITLE_CHARS: usize = 100;
pub const MAX_MESSAGE_BODY_CHARS: usize = 2000;

/// 校验创建/更新规则的输入；错误信息以字段名开头。
pub fn validate_rule_input(body: &Value) -> Result<(String, String, String, Value), String> {
    let name = body
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if name.is_empty() {
        return Err("name: 不能为空".to_string());
    }
    let event_type = body.get("event_type").and_then(Value::as_str).unwrap_or("");
    if !ALLOWED_EVENT_TYPES.contains(&event_type) {
        return Err(format!(
            "event_type: 不支持的取值 {event_type:?}（允许 {ALLOWED_EVENT_TYPES:?}）"
        ));
    }
    let action_type = body
        .get("action_type")
        .and_then(Value::as_str)
        .unwrap_or("");
    if !matches!(action_type, "webhook" | "message") {
        return Err("action_type: 必须是 webhook 或 message".to_string());
    }
    let config = body
        .get("action_config")
        .cloned()
        .unwrap_or(Value::Object(serde_json::Map::new()));
    match action_type {
        "webhook" => {
            let url = config.get("url").and_then(Value::as_str).unwrap_or("");
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return Err("action_config.url: 必须是 http(s) URL".to_string());
            }
        }
        _ => {
            let title = config.get("title").and_then(Value::as_str).unwrap_or("");
            let message = config.get("body").and_then(Value::as_str).unwrap_or("");
            if title.trim().is_empty() {
                return Err("action_config.title: 不能为空".to_string());
            }
            if title.chars().count() > MAX_MESSAGE_TITLE_CHARS {
                return Err(format!(
                    "action_config.title: 超过 {MAX_MESSAGE_TITLE_CHARS} 字"
                ));
            }
            if message.chars().count() > MAX_MESSAGE_BODY_CHARS {
                return Err(format!(
                    "action_config.body: 超过 {MAX_MESSAGE_BODY_CHARS} 字"
                ));
            }
        }
    }
    Ok((
        name.to_string(),
        event_type.to_string(),
        action_type.to_string(),
        config,
    ))
}

/// 管理出口：创建规则（name 唯一）。
#[allow(non_snake_case)]
pub async fn automation_rule_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    if !shared::middleware::is_admin(&pool, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let (name, event_type, action_type, config) =
        validate_rule_input(&body).map_err(AppError::BadRequest)?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "INSERT INTO x_automation_rule (name, event_type, action_type, action_config) \
             VALUES ($1, $2, $3, $4) ON CONFLICT (name) DO NOTHING \
             RETURNING id, name, enabled, event_type, action_type, action_config",
            &[&name, &event_type, &action_type, &config],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(row) => Ok(Json(ActionResult::success(row_to_json(&row)))),
        // 与既有约定一致：重复用 400 并带字段名。
        None => Err(AppError::BadRequest("name: 已存在".to_string())),
    }
}

/// 管理出口：更新规则（目前只开放 enabled）。
#[allow(non_snake_case)]
pub async fn automation_rule_update(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<i64>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    if !shared::middleware::is_admin(&pool, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let enabled = body
        .get("enabled")
        .and_then(Value::as_bool)
        .ok_or_else(|| AppError::BadRequest("enabled: 必须是布尔值".to_string()))?;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "UPDATE x_automation_rule SET enabled = $2, updated_at = now() \
             WHERE id = $1 RETURNING id, name, enabled, event_type, action_type, action_config",
            &[&id, &enabled],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

/// 管理出口：删除规则。
#[allow(non_snake_case)]
pub async fn automation_rule_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_session(session)?;
    if !shared::middleware::is_admin(&pool, &session.person_unique).await {
        return Err(AppError::Forbidden);
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "DELETE FROM x_automation_rule WHERE id = $1 RETURNING id",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(row_to_json(&row))))
}

#[cfg(test)]
mod switch_value_tests {
    use super::parse_switch_value;

    #[test]
    fn tolerant_parse_accepts_truthy_encodings() {
        for raw in ["true", " TRUE ", "True", "1", " yes ", "ON"] {
            assert!(parse_switch_value(raw), "{raw} 应解析为开");
        }
    }

    #[test]
    fn tolerant_parse_rejects_falsy_and_unknown() {
        for raw in ["false", "FALSE", "0", "no", "off", "", "  ", "truthy"] {
            assert!(!parse_switch_value(raw), "{raw} 应解析为关");
        }
    }
}

#[cfg(test)]
mod rule_write_tests {
    use super::*;

    fn json(v: Value) -> Value {
        v
    }

    /// 合法输入：message 与 webhook 两种。
    #[test]
    fn accepts_valid_inputs() {
        let ok = validate_rule_input(&json(serde_json::json!({
            "name": "notify", "event_type": "task_completed", "action_type": "message",
            "action_config": {"title": "标题", "body": "正文"}
        })));
        assert!(ok.is_ok(), "{ok:?}");
        let hook = validate_rule_input(&json(serde_json::json!({
            "name": "hook", "event_type": "task_completed", "action_type": "webhook",
            "action_config": {"url": "https://example.invalid/hook"}
        })));
        assert!(hook.is_ok(), "{hook:?}");
    }

    /// 非法输入逐字段点名。
    #[test]
    fn rejects_bad_inputs_with_field_names() {
        let cases: Vec<(Value, &str)> = vec![
            (
                serde_json::json!({"name": " ", "event_type": "task_completed", "action_type": "message", "action_config": {"title": "t"}}),
                "name:",
            ),
            (
                serde_json::json!({"name": "a", "event_type": "unknown_event", "action_type": "message", "action_config": {"title": "t"}}),
                "event_type:",
            ),
            (
                serde_json::json!({"name": "a", "event_type": "task_completed", "action_type": "email", "action_config": {}}),
                "action_type:",
            ),
            (
                serde_json::json!({"name": "a", "event_type": "task_completed", "action_type": "webhook", "action_config": {"url": "ftp://x"}}),
                "action_config.url:",
            ),
            (
                serde_json::json!({"name": "a", "event_type": "task_completed", "action_type": "message", "action_config": {"body": "b"}}),
                "action_config.title:",
            ),
        ];
        for (body, field) in cases {
            let err = validate_rule_input(&body).expect_err("必须拒绝");
            assert!(err.starts_with(field), "错误信息应以字段名开头：{err}");
        }
    }

    /// 非 admin：无会话时 401（u4_session 先判）。
    #[tokio::test]
    async fn create_requires_session() {
        let pool = shared::testing::test_pool();
        let res = automation_rule_create(
            Extension(pool),
            None,
            Json(serde_json::json!({"name": "x"})),
        )
        .await;
        assert!(matches!(res, Err(AppError::Unauthorized)), "无会话必须 401");
    }

    /// 非 admin（不可用库时 is_admin fail-closed）→ 403。
    #[tokio::test]
    async fn create_rejects_non_admin() {
        let pool = shared::testing::test_pool();
        let session = shared::testing::test_session("non-admin-person");
        let res = automation_rule_create(
            Extension(pool),
            Some(Extension(session)),
            Json(serde_json::json!({
                "name": "x", "event_type": "task_completed", "action_type": "message",
                "action_config": {"title": "t"}
            })),
        )
        .await;
        assert!(matches!(res, Err(AppError::Forbidden)), "非 admin 必须 403");
    }

    /// 非 admin 访问列表：同样 403。
    #[tokio::test]
    async fn list_rejects_non_admin() {
        let pool = shared::testing::test_pool();
        let session = shared::testing::test_session("non-admin-person");
        let res = automation_rules_list(
            Extension(pool),
            Some(Extension(session)),
            axum::extract::Query(std::collections::HashMap::new()),
        )
        .await;
        assert!(matches!(res, Err(AppError::Forbidden)), "非 admin 必须 403");
    }

    /// 带库（[ignore]）：列表读库；enabled=true 时只返回启用规则。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn list_filters_enabled_rules() {
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let _ = client
            .execute(
                "DELETE FROM x_automation_rule WHERE name LIKE 't986-%'",
                &[],
            )
            .await;
        // is_admin 夹具：人员行（含真 NOT NULL 列）+ admin 角色 + 关联。
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash, locked) \
                 VALUES ('t986-admin', 't986-admin-person', 'T986 Admin', 'x', false) \
                 ON CONFLICT (id) DO UPDATE SET unique_id = EXCLUDED.unique_id",
                &[],
            )
            .await
            .expect("admin 人员夹具");
        client
            .execute(
                "INSERT INTO auth_role (id, name, disable) VALUES ('t986-role', 'admin', false) \
                 ON CONFLICT (id) DO UPDATE SET name = 'admin', disable = false",
                &[],
            )
            .await
            .expect("admin 角色夹具");
        client
            .execute(
                "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
                 VALUES ('t986-admin', 't986-role', '') ON CONFLICT DO NOTHING",
                &[],
            )
            .await
            .expect("人员-角色夹具");
        client
            .execute(
                "INSERT INTO x_automation_rule (name, enabled, event_type, action_type) VALUES \
                 ('t986-on', true, 'task_completed', 'message'), \
                 ('t986-off', false, 'task_completed', 'message')",
                &[],
            )
            .await
            .unwrap();
        let session = shared::testing::test_session("t986-admin-person");
        let res = automation_rules_list(
            Extension(pool.clone()),
            Some(Extension(session)),
            axum::extract::Query(std::collections::HashMap::from([(
                "enabled".to_string(),
                "true".to_string(),
            )])),
        )
        .await
        .expect("列表应成功");
        let rules = res
            .0
            .data
            .unwrap()
            .get("rules")
            .unwrap()
            .as_array()
            .unwrap()
            .clone();
        let names: Vec<String> = rules
            .iter()
            .filter_map(|r| r.get("name").and_then(Value::as_str).map(str::to_string))
            .filter(|n| n.starts_with("t986-"))
            .collect();
        assert_eq!(names, vec!["t986-on".to_string()], "禁用规则不得出现");
        let _ = client
            .execute(
                "DELETE FROM x_automation_rule WHERE name LIKE 't986-%'",
                &[],
            )
            .await;
    }

    /// 带库（[ignore]）：创建 → 更新 enabled → 删除 的往返 + name 冲突。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn rule_crud_roundtrip() {
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else { return };
        let _ = client
            .execute(
                "DELETE FROM x_automation_rule WHERE name = 't984-roundtrip'",
                &[],
            )
            .await;
        let session = shared::testing::test_session("admin-person");
        // is_admin（shared_http/src/middleware/rbac.rs）要求：auth_person 行、角色 name=admin、
        // 角色未删未停用。auth_person.password_hash 等是真 NOT NULL 列，必须一并给值。
        client
            .execute(
                "INSERT INTO auth_person (id, unique_id, name, password_hash, locked) \
                 VALUES ('t984-admin', 'admin-person', 'T984 Admin', 'x', false) \
                 ON CONFLICT (id) DO UPDATE SET unique_id = EXCLUDED.unique_id",
                &[],
            )
            .await
            .expect("admin 人员夹具");
        client
            .execute(
                "INSERT INTO auth_role (id, name, disable) VALUES ('t984-role', 'admin', false) \
                 ON CONFLICT (id) DO UPDATE SET name = 'admin', disable = false",
                &[],
            )
            .await
            .expect("admin 角色夹具");
        client
            .execute(
                "INSERT INTO auth_person_role (person_id, role_id, unit_id) \
                 VALUES ('t984-admin', 't984-role', '') ON CONFLICT DO NOTHING",
                &[],
            )
            .await
            .expect("人员-角色夹具");
        let make = || {
            serde_json::json!({
                "name": "t984-roundtrip", "event_type": "task_completed",
                "action_type": "message", "action_config": {"title": "t", "body": "b"}
            })
        };
        let created = automation_rule_create(
            Extension(pool.clone()),
            Some(Extension(session.clone())),
            Json(make()),
        )
        .await
        .expect("创建应成功");
        let id = created
            .0
            .data
            .as_ref()
            .unwrap()
            .get("id")
            .unwrap()
            .as_i64()
            .unwrap();
        // name 冲突 → 400 带字段名
        let dup = automation_rule_create(
            Extension(pool.clone()),
            Some(Extension(session.clone())),
            Json(make()),
        )
        .await;
        assert!(
            matches!(dup, Err(AppError::BadRequest(ref m)) if m.starts_with("name:")),
            "重复 name 必须 400 并点名"
        );
        let updated = automation_rule_update(
            Extension(pool.clone()),
            Some(Extension(session.clone())),
            axum::extract::Path(id),
            Json(serde_json::json!({"enabled": false})),
        )
        .await
        .expect("更新应成功");
        assert_eq!(
            updated.0.data.as_ref().unwrap().get("enabled"),
            Some(&Value::Bool(false))
        );
        let deleted = automation_rule_delete(
            Extension(pool.clone()),
            Some(Extension(session)),
            axum::extract::Path(id),
        )
        .await;
        assert!(deleted.is_ok(), "删除应成功");
        let gone = automation_rule_delete(
            Extension(pool),
            Some(Extension(shared::testing::test_session("admin-person"))),
            axum::extract::Path(id),
        )
        .await;
        assert!(matches!(gone, Err(AppError::NotFound)), "重复删除必须 404");
    }
}

#[cfg(test)]
mod automation_tests {
    use super::*;
    use chrono::TimeZone;

    fn at(minute: i64) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap() + Duration::minutes(minute)
    }

    fn event(task: &str, person: &str) -> AutomationEvent {
        AutomationEvent {
            event_type: EVENT_TASK_COMPLETED.to_string(),
            task_id: task.to_string(),
            person: person.to_string(),
            occurred_at: at(0),
        }
    }

    /// 规则表把 task_completed → 站内信串起来，且事件重放两次只投递一条。
    #[test]
    fn automation_task_completed_replay_delivers_once() {
        let ev = event("task-1", "person-a");
        let first = plan_actions(&ev, AUTOMATION_RULES).expect("规划");
        let replay = plan_actions(&ev, AUTOMATION_RULES).expect("重放规划");
        assert_eq!(first.len(), 1);
        assert_eq!(first, replay, "重放必须产出同一动作（同 id/同键）");
        let mut sink = MemorySink::default();
        assert_eq!(sink.deliver(&first), 1);
        assert_eq!(sink.deliver(&replay), 0, "重放不得再投递");
        assert_eq!(sink.len(), 1);
    }

    /// 幂等键与 occurred_at 无关：重放时间不同仍是同一键。
    #[test]
    fn automation_key_ignores_replay_time() {
        let a = event("task-2", "person-a");
        let mut b = a.clone();
        b.occurred_at = at(90);
        assert_eq!(automation_key("r", &a), automation_key("r", &b));
    }

    /// 超时提醒：恰好到点不提醒；+1 秒提醒一次；推进 1 小时/25 小时不重复。
    #[test]
    fn automation_timeout_clock_boundaries() {
        let sla = Duration::hours(24);
        let task = PendingApproval {
            task_id: "task-3".to_string(),
            person: "person-a".to_string(),
            arrived_at: at(0),
        };
        let tasks = [task];
        assert!(
            plan_timeout_reminders(at(24 * 60 - 1), sla, &tasks)
                .unwrap()
                .is_empty(),
            "未到 SLA 不应提醒"
        );
        assert!(
            plan_timeout_reminders(at(24 * 60), sla, &tasks)
                .unwrap()
                .is_empty(),
            "恰好到点（now == deadline）不算超时"
        );
        let first = plan_timeout_reminders(at(24 * 60 + 1), sla, &tasks).unwrap();
        assert_eq!(first.len(), 1);
        let one_hour_later = plan_timeout_reminders(at(24 * 60 + 61), sla, &tasks).unwrap();
        assert_eq!(first, one_hour_later, "推进 1 小时不得重复提醒");
        let much_later = plan_timeout_reminders(at(48 * 60), sla, &tasks).unwrap();
        assert_eq!(first, much_later, "同一 SLA 窗口只提醒一次");
    }

    /// 目标越界/越权必须明确拒绝（不静默成功）。
    #[test]
    fn automation_rejects_out_of_bounds_and_privileged_targets() {
        for target in [
            "",
            "*",
            "role:admin",
            "system:engine",
            "admin:root",
            "bad target!",
        ] {
            assert!(
                validate_target(target).is_err(),
                "目标 {target:?} 必须被拒绝"
            );
        }
        // 越权与越界必须是两种可区分的原因：`all`/`everyone` 字符集合法，
        // 只能由特权目标判据拒掉（否则删掉该判据测试仍绿）。
        for target in ["all", "everyone"] {
            assert_eq!(
                validate_target(target).unwrap_err(),
                AutomationError::PrivilegedTarget(target.to_string()),
                "通配目标必须按越权拒绝"
            );
        }
        assert!(validate_target("person-a@P").is_ok());
        assert!(plan_actions(&event("task-4", "*"), AUTOMATION_RULES).is_err());
    }
}

/// 超时 tick 的纯规划部分：先跳过没有负责人的任务（否则 validate_target 会整批失败），
/// 其余交给 plan_timeout_reminders（可注入时钟、幂等键 = task_id + deadline）。
pub fn plan_timeout_tick(
    now: DateTime<Utc>,
    sla: Duration,
    tasks: &[PendingApproval],
) -> Result<Vec<PlannedAction>, AutomationError> {
    let with_person: Vec<PendingApproval> = tasks
        .iter()
        .filter(|t| !t.person.trim().is_empty())
        .cloned()
        .collect();
    plan_timeout_reminders(now, sla, &with_person)
}

/// 一次超时扫描 + 投递。`now` 由调度器注入（本函数不取时钟）。
///
/// 幂等由 `x_message_instant` 主键 + `ON CONFLICT DO NOTHING` 保证：多 worker 同时 tick
/// 也只是各自尝试插入，最终只有一行。返回真正新插入的条数。
pub async fn run_timeout_tick(
    client: &impl deadpool_postgres::GenericClient,
    now: DateTime<Utc>,
    sla: Duration,
) -> Result<usize, AppError> {
    let rows = client
        .query(
            "SELECT id, person, COALESCE(start_time, create_time) AS arrived_at FROM x_task \
             WHERE deleted_at IS NULL AND task_status IN ('active','pending','processing') \
             AND COALESCE(start_time, create_time) IS NOT NULL",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let tasks: Vec<PendingApproval> = rows
        .iter()
        .filter_map(|row| {
            let arrived_at: Option<chrono::NaiveDateTime> = row.get("arrived_at");
            Some(PendingApproval {
                task_id: row.get("id"),
                person: row.get::<_, Option<String>>("person").unwrap_or_default(),
                arrived_at: arrived_at?.and_utc(),
            })
        })
        .collect();
    let actions =
        plan_timeout_tick(now, sla, &tasks).map_err(|e| AppError::BadRequest(e.to_string()))?;
    deliver_in_app_messages(client, &actions).await
}

#[cfg(test)]
mod timeout_tick_tests {
    use super::*;
    use chrono::TimeZone;

    fn at(seconds: i64) -> DateTime<Utc> {
        Utc.timestamp_opt(seconds, 0).unwrap()
    }

    fn task(id: &str, person: &str, arrived: DateTime<Utc>) -> PendingApproval {
        PendingApproval {
            task_id: id.to_string(),
            person: person.to_string(),
            arrived_at: arrived,
        }
    }

    const SLA: Duration = Duration::hours(24);

    /// 带库（[ignore]）：同一 now 连跑两遍 tick 只新增一行消息。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn t771_timeout_tick_is_idempotent() {
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else {
            eprintln!("skip t771: database unreachable");
            return;
        };
        let _ = client
            .execute(
                "DELETE FROM x_message_instant WHERE person = 't771-person'",
                &[],
            )
            .await;
        let _ = client
            .execute("DELETE FROM x_task WHERE id = 't771-task'", &[])
            .await;
        let arrived: chrono::NaiveDateTime =
            (chrono::Utc::now() - chrono::Duration::hours(48)).naive_utc();
        client
            .execute(
                "INSERT INTO x_task (id, work, person, task_status, create_time) VALUES ($1,$2,$3,$4,$5)",
                &[&"t771-task", &"t771-work", &"t771-person", &"active", &arrived],
            )
            .await
            .unwrap();
        let now = chrono::Utc::now();
        let sla = chrono::Duration::hours(24);
        let inserted = run_timeout_tick(&client, now, sla).await.unwrap();
        let count_first: i64 = client
            .query_one(
                "SELECT count(*) FROM x_message_instant WHERE person = 't771-person'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        let _ = run_timeout_tick(&client, now, sla).await.unwrap();
        let count_second: i64 = client
            .query_one(
                "SELECT count(*) FROM x_message_instant WHERE person = 't771-person'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert!(count_first >= 1, "到点任务必须提醒（本次插入 {inserted}）");
        assert_eq!(count_first, count_second, "同一 now 重跑不得新增消息");
        let _ = client
            .execute(
                "DELETE FROM x_message_instant WHERE person = 't771-person'",
                &[],
            )
            .await;
        let _ = client
            .execute("DELETE FROM x_task WHERE id = 't771-task'", &[])
            .await;
    }

    /// 带库（[ignore]）：ticker 启动后会真的调用 run_timeout_tick。
    /// 把 lib.rs ticker 里的调用删掉 → 消息数为 0 → 本用例红。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn t775_ticker_triggers_timeout_tick() {
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else {
            eprintln!("skip t775: database unreachable");
            return;
        };
        let _ = client
            .execute(
                "DELETE FROM x_message_instant WHERE person = 't775-person'",
                &[],
            )
            .await;
        let _ = client
            .execute("DELETE FROM x_task WHERE id = 't775-task'", &[])
            .await;
        let arrived: chrono::NaiveDateTime =
            (chrono::Utc::now() - chrono::Duration::hours(48)).naive_utc();
        client
            .execute(
                "INSERT INTO x_task (id, work, person, task_status, create_time) VALUES ($1,$2,$3,$4,$5)",
                &[&"t775-task", &"t775-work", &"t775-person", &"active", &arrived],
            )
            .await
            .unwrap();
        drop(client);

        let registry = crate::timer::TimerRegistry::with_pool(pool.clone());
        registry.start_background_with_interval(std::time::Duration::from_millis(50));

        let mut count: i64 = 0;
        for _ in 0..40 {
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
            let client = pool.get().await.unwrap();
            count = client
                .query_one(
                    "SELECT count(*) FROM x_message_instant WHERE person = 't775-person'",
                    &[],
                )
                .await
                .unwrap()
                .get(0);
            if count > 0 {
                break;
            }
        }
        assert!(count > 0, "ticker 没有调用 run_timeout_tick（消息数为 0）");
        let cleanup = pool.get().await.unwrap();
        let _ = cleanup
            .execute(
                "DELETE FROM x_message_instant WHERE person = 't775-person'",
                &[],
            )
            .await;
        let _ = cleanup
            .execute("DELETE FROM x_task WHERE id = 't775-task'", &[])
            .await;
    }

    #[test]
    fn exactly_at_deadline_is_not_overdue() {
        let arrived = at(0);
        let out = plan_timeout_tick(arrived + SLA, SLA, &[task("t1", "p1", arrived)]).unwrap();
        assert!(out.is_empty(), "恰好到点不算超时：{out:?}");
    }

    #[test]
    fn one_second_after_deadline_replays_once() {
        let arrived = at(0);
        let now = arrived + SLA + Duration::seconds(1);
        let first = plan_timeout_tick(now, SLA, &[task("t1", "p1", arrived)]).unwrap();
        assert_eq!(first.len(), 1);
        let replay = plan_timeout_tick(now, SLA, &[task("t1", "p1", arrived)]).unwrap();
        assert_eq!(first, replay, "重放必须得到同一幂等键/消息 id");
        let mut sink = MemorySink::default();
        assert_eq!(sink.deliver(&first), 1);
        assert_eq!(sink.deliver(&replay), 0, "重放不得重复投递");
    }

    #[test]
    fn advancing_further_does_not_repeat_in_same_window() {
        let arrived = at(0);
        let a = plan_timeout_tick(
            arrived + SLA + Duration::hours(1),
            SLA,
            &[task("t1", "p1", arrived)],
        )
        .unwrap();
        let b = plan_timeout_tick(
            arrived + SLA + Duration::hours(25),
            SLA,
            &[task("t1", "p1", arrived)],
        )
        .unwrap();
        assert_eq!(a, b, "同一 SLA 窗口只提醒一次");
    }

    #[test]
    fn tasks_without_person_are_skipped_without_error() {
        let arrived = at(0);
        let out = plan_timeout_tick(
            arrived + SLA + Duration::seconds(1),
            SLA,
            &[task("t1", "", arrived), task("t2", "p2", arrived)],
        )
        .unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].target, "p2");
    }
}

/// 事务内幂等入队：同一个 `event_key` 只入队一次，返回是否**新**入队。
///
/// `event_key` 用 [`automation_key`] 生成（`automation:<rule>:<event>:<task_id>`）。
/// 在业务事务里调用：业务回滚 → 事件一起回滚；业务提交 → 事件与状态原子一致
/// （事务性 outbox，迁移 125）。本函数不发网络请求。
pub async fn enqueue_automation_event(
    client: &impl deadpool_postgres::GenericClient,
    rule_id: &str,
    event_type: &str,
    event_key: &str,
    payload: &serde_json::Value,
) -> Result<bool, AppError> {
    let inserted = client
        .execute(
            "INSERT INTO x_automation_outbox (rule_id, event_type, event_key, payload) \
             VALUES ($1, $2, $3, $4) ON CONFLICT (event_key) DO NOTHING",
            &[&rule_id, &event_type, &event_key, payload],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(inserted > 0)
}

#[cfg(test)]
mod outbox_tests {
    use super::*;

    /// 带库（[ignore]）：同键两次只入队一次；不同键两次入队两次；payload 原样；status 初始 pending。
    #[tokio::test]
    #[ignore = "requires a running PostgreSQL server"]
    async fn outbox_enqueue_is_idempotent() {
        let pool = shared::testing::test_pool();
        let Ok(client) = pool.get().await else {
            eprintln!("skip outbox test: database unreachable");
            return;
        };
        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE rule_id = 't969-test'",
                &[],
            )
            .await;
        let payload = serde_json::json!({"task": "t-1", "nested": [1, 2]});
        let key1 = "automation:t969-test:task_completed:t-1";
        let key2 = "automation:t969-test:task_completed:t-2";

        assert!(
            enqueue_automation_event(&client, "t969-test", "task_completed", key1, &payload)
                .await
                .unwrap(),
            "首次必须入队"
        );
        assert!(
            !enqueue_automation_event(&client, "t969-test", "task_completed", key1, &payload)
                .await
                .unwrap(),
            "同键第二次不得入队"
        );
        assert!(
            enqueue_automation_event(&client, "t969-test", "task_completed", key2, &payload)
                .await
                .unwrap(),
            "不同键必须入队"
        );

        let count: i64 = client
            .query_one(
                "SELECT count(*) FROM x_automation_outbox WHERE rule_id = 't969-test'",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(count, 2, "同键去重、不同键各自一行");

        let row = client
            .query_one(
                "SELECT payload, status FROM x_automation_outbox WHERE event_key = $1",
                &[&key1],
            )
            .await
            .unwrap();
        let stored: serde_json::Value = row.get("payload");
        assert_eq!(stored, payload, "payload 必须原样保存");
        assert_eq!(
            row.get::<_, String>("status"),
            "pending",
            "初始状态必须是 pending"
        );

        let _ = client
            .execute(
                "DELETE FROM x_automation_outbox WHERE rule_id = 't969-test'",
                &[],
            )
            .await;
    }
}
