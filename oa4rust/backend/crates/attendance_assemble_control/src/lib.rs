// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

#![allow(dead_code, non_snake_case)]
use axum::{
    extract::{Extension, Path, Query},
    Json, Router,
};
use deadpool_postgres::Pool;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared::{
    db::dialect,
    db::keyset::{next_where, KeyColumn, KeySet, SortDir},
    error::AppError,
    response::ActionResult,
};

pub const API_BASE: &str = "/attendance_assemble_control";
pub mod routes;

// ── O33：keyset 分页的复合排序键 ───────────────────────────────────────────
// 游标仍是上一页末行的 id（旧契约不变）；分页条件改为按 (排序键..., id) 的
// 行值比较，并按同一组键排序，避免 `id > $1` 与 `ORDER BY 另一列` 组合造成
// 漏行/重行。NULL 统一 NULLS LAST（见 shared::db::keyset）。
// 以下列在考勤库中均为 TEXT（见 032 migration），NULL 归一为 ''。
const CREATED_AT_COL: &[KeyColumn] = &[KeyColumn::text("create_time")];
const DATE_COL: &[KeyColumn] = &[KeyColumn::text("date")];
const HOLIDAY_DATE_COL: &[KeyColumn] = &[KeyColumn::text("holiday_date")];
const WORK_DATE_COL: &[KeyColumn] = &[KeyColumn::text("work_date")];
// O34：year 恒 4 位定宽，字典序与数值序等价，保留文本语义；
// month 是月份数字，TEXT 未补零时 '10' < '2'，必须按数字语义排序。
// 两者都经同一 `KeySet` 生成排序键与游标键（O33 的单一来源约束）。
const YEAR_MONTH_COL: &[KeyColumn] = &[KeyColumn::text("year"), KeyColumn::numeric_text("month")];

/// next 页的游标条件与排序键一致（见 shared::db::keyset::next_where）。
fn keyset_next_where(ks: &KeySet<'_>) -> String {
    next_where(ks)
}

fn month_keyset(table: &'static str) -> KeySet<'static> {
    KeySet {
        table,
        columns: YEAR_MONTH_COL,
        dir: SortDir::Desc,
        tiebreak: "id",
    }
}

fn date_keyset(table: &'static str, column: &'static [KeyColumn]) -> KeySet<'static> {
    KeySet {
        table,
        columns: column,
        dir: SortDir::Asc,
        tiebreak: "id",
    }
}

#[cfg(test)]
#[allow(clippy::module_inception)]
mod creator_columns_tests;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod security_gate_tests;
#[cfg(test)]
mod security_gate_tests_b63;
#[cfg(test)]
mod security_gate_tests_idor_b6;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;
#[cfg(test)]
mod tests_u2;
#[cfg(test)]
mod tests_u2_legacy;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlRule {
    pub id: String,
    pub rule_name: String,
    pub rule_type: String,
    pub enabled: bool,
    pub description: Option<String>,
}

fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

/// F2：考勤明细读面的人员范围。
///
/// 管理员看全公司（`None`，不过滤）；其他人只看本人（`Some(person_unique)`）。
/// 口径：本人 / 全公司两级（直属下级需要组织树遍历，本轮不做）。
async fn detail_person_scope(pool: &Pool, session: &shared::session::Session) -> Option<String> {
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        None
    } else {
        Some(session.person_unique.clone())
    }
}

/// t168：把明细行的 `person_id` 批量解析成可读姓名。
///
/// 两级来源，先 `auth_person.unique_id`（考勤历史行存的是 unique_id），未命中的
/// 再用 `x_org_person.id` 兜底（组织人员以 id 落库）。两级都查不到时该人的姓名
/// 留空串，**绝不**回退成 `person_id` 本身——直出内部标识会把 id 当姓名展示，
/// 与前端「解析不到就显示 — 」的口径冲突。
async fn resolve_person_names(
    client: &deadpool_postgres::Client,
    person_ids: &[String],
) -> Result<std::collections::HashMap<String, String>, AppError> {
    use std::collections::HashMap;
    let mut names: HashMap<String, String> = HashMap::new();
    if person_ids.is_empty() {
        return Ok(names);
    }

    let ids: Vec<&str> = person_ids.iter().map(String::as_str).collect();
    let rows = client
        .query(
            "SELECT unique_id, name FROM auth_person \
             WHERE unique_id = ANY($1) AND deleted_at IS NULL",
            &[&ids],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    for row in &rows {
        let uid: Option<String> = row.get("unique_id");
        let name: Option<String> = row.get("name");
        if let (Some(uid), Some(name)) = (uid, name) {
            names.entry(uid).or_insert(name);
        }
    }

    // 兜底：只在首选表没命中的人里再查一次，避免无谓的全量 ANY 扫描。
    let missing: Vec<&str> = ids
        .iter()
        .copied()
        .filter(|id| !names.contains_key(*id))
        .collect();
    if !missing.is_empty() {
        let rows = client
            .query(
                "SELECT id, name FROM x_org_person WHERE id = ANY($1) AND deleted_at IS NULL",
                &[&missing],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        for row in &rows {
            let id: Option<String> = row.get("id");
            let name: Option<String> = row.get("name");
            if let (Some(id), Some(name)) = (id, name) {
                names.entry(id).or_insert(name);
            }
        }
    }

    Ok(names)
}

/// t208：把打卡记录的 create_time（如 2026-12-11 03:58:30.28349+08）归一化为
/// 分钟级 YYYY-MM-DD HH:MM：去掉秒、微秒与时区后缀；形状不识别时原样返回。
fn normalize_minute_time(raw: &str) -> String {
    let s = raw.trim().replace('T', " ");
    let b = s.as_bytes();
    if b.len() >= 16 && b[4] == b'-' && b[7] == b'-' && b[10] == b' ' && b[13] == b':' {
        return s.get(..16).unwrap_or(s.as_str()).to_string();
    }
    s
}

/// t208：YYYY-MM-DD HH:MM → 自 1970-01-01 起的分钟数（用于算工时差）。
/// 纯日历算法（Howard Hinnant days_from_civil），不引入时区。
fn minutes_since_epoch(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 16 {
        return None;
    }
    let year: i64 = s.get(0..4)?.parse().ok()?;
    let month: i64 = s.get(5..7)?.parse().ok()?;
    let day: i64 = s.get(8..10)?.parse().ok()?;
    let hour: i64 = s.get(11..13)?.parse().ok()?;
    let minute: i64 = s.get(14..16)?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 1440 + hour * 60 + minute)
}

/// 读归属谓词（写进 SQL `WHERE`，NULL fail-closed）：行的任一带归属列命中本人，
/// 或调用者具备 admin 角色。`owner_cols` 允许多列（如同时认 `creator` 与
/// `creator_person`：部分历史表只写后者），`actor_ph` 传占位符（如 `$2`）。
/// 与批次 4 `organization_assemble_control` 的 `owner_scope` 同构，理由同源：
/// 读权限 = 本人 OR 管理员。
fn owner_scope(owner_cols: &[&str], actor_ph: &str) -> String {
    let owned = owner_cols
        .iter()
        .map(|col| format!("{col} = {actor_ph}"))
        .collect::<Vec<_>>()
        .join(" OR ");
    format!(
        "(({owned}) OR EXISTS(\
           SELECT 1 FROM auth_person ap \
             JOIN auth_person_role apr ON apr.person_id = ap.id \
             JOIN auth_role ar ON ar.id = apr.role_id \
            WHERE (ap.unique_id = {actor_ph} OR ap.id = {actor_ph}) \
              AND ar.name = 'admin' AND ar.deleted_at IS NULL AND ar.disable = false))"
    )
}

/// 归属读命中 0 行时返回「该 id 是否存在」，由调用方决定 403 还是维持原 not found 信封。
/// 此查询只用于选错误码，授权判定已在主查询的 `WHERE` 内。
async fn owned_read_row_exists(
    client: &deadpool_postgres::Client,
    table: &str,
    id: &str,
) -> Result<bool, AppError> {
    let sql = format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id = $1) AS row_exists");
    Ok(client
        .query_one(&sql, &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get::<_, bool>("row_exists"))
}

pub async fn list_control_rules(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, rule_name, rule_type, enabled, description FROM x_attendance_assemble_control_rule ORDER BY create_time",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "ruleName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("rule_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "ruleType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("rule_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "enabled".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("enabled").unwrap_or(false)),
                ),
                (
                    "description".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("description")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

// ── rule/create + statistics/list（前端斜杠口径补齐）──────────────────
#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn create_control_rule(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 考勤控制规则管理，表无归属列（ownerless）⇒ 管理员档。
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let rule_name = payload
        .get("ruleName")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let rule_type = payload
        .get("ruleType")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let enabled = match payload.get("enabled") {
        None => false,
        Some(v) => v
            .as_bool()
            .ok_or_else(|| AppError::BadRequest("enabled must be a boolean".to_string()))?,
    };
    let description = payload
        .get("description")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();

    client
        .execute(
            "INSERT INTO x_attendance_assemble_control_rule (id, rule_name, rule_type, enabled, description, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, NOW(), NOW())",
            &[
                &id,
                &rule_name,
                &rule_type,
                &enabled,
                &description,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("ruleName".to_string(), Value::String(rule_name)),
            ("ruleType".to_string(), Value::String(rule_type)),
            ("enabled".to_string(), Value::Bool(enabled)),
            ("description".to_string(), Value::String(description)),
        ]),
    ))))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn list_statistics(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄，口径与同 crate 已交付的 detail 三族一致
    // （require_session 无会话 → 401；detail_person_scope：admin=全公司(None)、其他人=本人(Some)）。
    // 本端是「按 date 分组的 COUNT(*) 聚合」，含 person_id 维度的 PII 面，不能匿名全表读。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    // 独立 COUNT(*)：聚合行数是「日期组数」而非记录数，故用同谓词子查询独立计数，
    // 不再依赖 data.len()。信封 count 仍是「本批行数」语义（此处=日期组数），前端翻页不受影响。
    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM (SELECT 1 FROM x_attendance_detail \
             WHERE ($1::text IS NULL OR person_id = $1::text) GROUP BY date) day_groups",
            &[&scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    let rows = client
        .query(
            "SELECT date, COUNT(*)::int AS records, MAX(status) AS status \
             FROM x_attendance_detail WHERE ($1::text IS NULL OR person_id = $1::text) \
             GROUP BY date ORDER BY date DESC",
            &[&scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "date".to_string(),
                    Value::String(row.get::<_, Option<String>>("date").unwrap_or_default()),
                ),
                (
                    "records".to_string(),
                    Value::Number(serde_json::Number::from(row.get::<_, i32>("records"))),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        0,
    )))
}

#[axum::debug_handler]
/// DELETE /attendance/assemble/control/rule/{id} — 删除考勤规则
#[allow(non_snake_case)]
pub async fn delete_control_rule(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 考勤控制规则管理，表无归属列（ownerless）⇒ 管理员档。
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            &dialect().format_sql("DELETE FROM x_attendance_assemble_control_rule WHERE id = $1"),
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("deleted".to_string(), Value::Bool(result > 0))]),
    ))))
}

pub async fn toggle_control_rule(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 考勤控制规则管理，表无归属列（ownerless）⇒ 管理员档。
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let enabled: bool = match payload.get("enabled") {
        None => false,
        Some(v) => v
            .as_bool()
            .ok_or_else(|| AppError::BadRequest("enabled must be a boolean".to_string()))?,
    };

    let result = client
        .execute(
            &dialect().format_sql(
                "UPDATE x_attendance_assemble_control_rule SET enabled = $1 WHERE id = $2",
            ),
            &[&enabled, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("control rule not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("enabled".to_string(), Value::Bool(enabled)),
            (
                "updated".to_string(),
                Value::Number(serde_json::Number::from(result as i64)),
            ),
        ]),
    ))))
}

pub fn attendance_assemble_control_router(pool: Pool) -> Router {
    routes::attendance_assemble_control_routes(pool)
}

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    crate::routes::attendance_assemble_control_routes(pool)
}

/// GET /attendance/assemble/control/attendanceadmin/list/all
pub async fn attendanceadmin_list_all(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：本表无 person 归属列（配置类），只补会话门，不加人员谓词。
    let _session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, person_id, unit_id, creator, create_time FROM x_attendance_admin ORDER BY create_time DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendanceadmin/{id}
pub async fn attendanceadmin_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &dialect().format_sql(&format!(
                "SELECT id, person_id, unit_id, creator, create_time FROM x_attendance_admin WHERE id = $1 AND {}",
                owner_scope(&["creator"], "$2")
            )),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            if owned_read_row_exists(&client, "x_attendance_admin", &id).await? {
                return Err(AppError::Forbidden);
            }
            // F8：无结果不再静默返回 null（前端无法区分空态与缺字段）；按 2003 契约
            // 返回带真实字段名、值为空串的空对象，保留 type=success 兼容。
            let empty = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(String::new())),
                ("personId".to_string(), Value::String(String::new())),
                ("unitId".to_string(), Value::String(String::new())),
                ("creator".to_string(), Value::String(String::new())),
                ("createTime".to_string(), Value::String(String::new())),
            ]));
            Ok(Json(ActionResult::success(empty)))
        }
    }
}

/// POST /attendance/assemble/control/attendanceappealInfo/appeal/{id}
pub async fn attendanceappealInfo_appeal_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 申诉处理：归属谓词进 `WHERE`（申请人本人或管理员），不做「先查后判」。
    // 请求体 `status` 仍按原逻辑读取（写值来源另记待修）。
    let session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let me = session.person_unique;

    let status = payload
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("appealed");

    let result = client
        .execute(
            "UPDATE x_attendance_appeal_info SET appeal_status = $1, update_time = NOW() \
              WHERE id = $2 \
                AND (NULLIF(BTRIM(person_id), '') = $3 \
                     OR NULLIF(BTRIM(creator), '') = $3 \
                     OR EXISTS(SELECT 1 FROM auth_person p \
                                 JOIN auth_person_role pr ON pr.person_id = p.id \
                                 JOIN auth_role r ON r.id = pr.role_id \
                                WHERE (p.unique_id = $3 OR p.id = $3) \
                                  AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false))",
            &[&status, &id, &me],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        // 区分 403/404：存在性读不参与授权，判定已由上面的 UPDATE 完成。
        let exists = client
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM x_attendance_appeal_info WHERE id = $1) AS row_exists",
                &[&id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .try_get::<_, bool>("row_exists")
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        return if exists {
            Err(AppError::Forbidden)
        } else {
            Ok(Json(ActionResult::error("attendance appeal not found")))
        };
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id.to_string())),
            ("status".to_string(), Value::String(status.to_string())),
            (
                "updated".to_string(),
                Value::Number(serde_json::Number::from(result as i64)),
            ),
        ]),
    ))))
}

/// GET /attendance/assemble/control/attendanceconfig/list
pub async fn attendanceconfig_list(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, value, category, creator, create_time FROM x_attendance_config ORDER BY create_time DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
                (
                    "category".to_string(),
                    Value::String(row.get::<_, Option<String>>("category").unwrap_or_default()),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// POST /attendance/assemble/control/attendanceconfig/save
pub async fn attendanceconfig_save(
    pool: Extension<Pool>,
    axum::extract::Json(payload): axum::extract::Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let id = payload
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let name = payload
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let value = payload
        .get("value")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    let category = payload.get("category").and_then(|v| v.as_str());
    let creator = payload
        .get("creator")
        .and_then(|v| v.as_str())
        .unwrap_or("system");

    let existing = client
        .query_opt("SELECT id FROM x_attendance_config WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let result = if existing.is_some() {
        client
            .execute(
                "UPDATE x_attendance_config SET name = $1, value = $2, category = $3 WHERE id = $4",
                &[&name, &value, &category, &id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        let new_id = if id.is_empty() {
            uuid::Uuid::new_v4().to_string()
        } else {
            id.to_string()
        };
        client
            .execute(
                "INSERT INTO x_attendance_config (id, name, value, category, creator, create_time) VALUES ($1, $2, $3, $4, $5, NOW())",
                &[&new_id, &name, &value, &category, &creator],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };

    if result == 0 {
        return Ok(Json(ActionResult::error("attendance config not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id.to_string())),
            ("name".to_string(), Value::String(name.to_string())),
            ("value".to_string(), Value::String(value.to_string())),
            (
                "saved".to_string(),
                Value::Number(serde_json::Number::from(result as i64)),
            ),
        ]),
    ))))
}

/// POST /attendance/assemble/control/attendanceappealInfo/archive/{id}
pub async fn attendanceappealInfo_archive_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 归档会把申诉移出待审批队列，与同表 audit / check / workflow_sync 同属管理员动作 ⇒ admin 档。
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_attendance_appeal_info SET archived = true, update_time = NOW() WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("attendance appeal not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "archived".to_string(),
                Value::Number(serde_json::Number::from(result as i64)),
            ),
        ]),
    ))))
}

/// POST /attendance/assemble/control/attendanceappealInfo/audit
pub async fn attendanceappealInfo_audit(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let id = payload
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let audit_status = payload
        .get("auditStatus")
        .and_then(|v| v.as_str())
        .unwrap_or("approved");

    let result = client
        .execute(
            "UPDATE x_attendance_appeal_info SET audit_status = $1, update_time = NOW() WHERE id = $2",
            &[&audit_status, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("attendance appeal not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "audited".to_string(),
                Value::Number(serde_json::Number::from(result as i64)),
            ),
        ]),
    ))))
}

/// POST /attendance/assemble/control/attendanceappealInfo/check
pub async fn attendanceappealInfo_check(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let id = payload
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let checked = payload
        .get("checked")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    let result = client
        .execute(
            "UPDATE x_attendance_appeal_info SET checked = $1, update_time = NOW() WHERE id = $2",
            &[&checked, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("attendance appeal not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("checked".to_string(), Value::Bool(checked)),
        ]),
    ))))
}

/// GET /attendance/assemble/control/attendanceappealInfo/filter/list/{id}/next/{count}
pub async fn attendanceappealInfo_filter_list_id_next_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。保留原 keyset 谓词（游标仍只能在本人行之间移动），
    // 仅在 WHERE 末尾 AND 上 person_id 归属；d.cast_bigint_param(2) 的 $2 位置不变，scope 走 $3。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let d = dialect();
    let ks = date_keyset("x_attendance_appeal_info", CREATED_AT_COL);
    let sql = format!(
        "SELECT id, person_id, appeal_status, creator, create_time FROM x_attendance_appeal_info WHERE {} AND ($3::text IS NULL OR person_id = $3::text) ORDER BY {} LIMIT {}",
        keyset_next_where(&ks),
        ks.order_by(false),
        d.cast_bigint_param(2),
    );
    let rows = client
        .query(&sql, &[&id, &count, &scope])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("appeal_status")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendanceappealInfo/filter/list/{id}/prev/{count}
pub async fn attendanceappealInfo_filter_list_id_prev_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄，与 next 同口径（保留 keyset 谓词，只追加 person_id 归属）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let d = dialect();
    let ks = date_keyset("x_attendance_appeal_info", CREATED_AT_COL);
    let sql = format!(
        "SELECT id, person_id, appeal_status, creator, create_time FROM x_attendance_appeal_info WHERE {} AND ($3::text IS NULL OR person_id = $3::text) ORDER BY {} LIMIT {}",
        ks.predicate(false),
        ks.order_by(true),
        d.cast_bigint_param(2),
    );
    let rows = client
        .query(&sql, &[&id, &count, &scope])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("appeal_status")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendanceappealInfo/manager/list/{id}/next/{count}
pub async fn attendanceappealInfo_manager_list_id_next_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。保留既有 creator = 'manager' 过滤；LIMIT 占位符仍是 $3，
    // scope 顺延到 $4，绑定数组追加 actor。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let ks = date_keyset("x_attendance_appeal_info", CREATED_AT_COL);
    let rows = client
        .query(
            &format!(
                "SELECT id, person_id, appeal_status, creator, create_time FROM x_attendance_appeal_info WHERE {} AND creator = $2 AND ($4::text IS NULL OR person_id = $4::text) ORDER BY {} LIMIT $3",
                keyset_next_where(&ks),
                ks.order_by(false),
            ),
            &[&id, &"manager", &count, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("appeal_status")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// POST /attendance/assemble/control/attendanceappealInfo/workflow/appeal/{id}
pub async fn attendanceappealInfo_workflow_appeal_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 申述工作流推进：同族 workflow_sync 已是 admin 档；本把整行改 workflow_status，
    // 属管理动作，admin 档（无会话 401 / 非 admin 403），门插在 pool.get() 前。
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_attendance_appeal_info SET workflow_status = 'appealed', update_time = NOW() WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("attendance appeal not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "workflowAppealed".to_string(),
                Value::Number(serde_json::Number::from(result as i64)),
            ),
        ]),
    ))))
}

/// POST /attendance/assemble/control/attendanceappealInfo/workflow/sync
pub async fn attendanceappealInfo_workflow_sync(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let appeal_id = payload
        .get("appealId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let result = client
        .execute(
            "UPDATE x_attendance_appeal_info SET workflow_synced = true, update_time = NOW() WHERE id = $1",
            &[&appeal_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("attendance appeal not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "synced".to_string(),
            Value::Number(serde_json::Number::from(result as i64)),
        )]),
    ))))
}

/// GET /attendance/assemble/control/attendanceappealInfo/{id}
pub async fn attendanceappealInfo_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, person_id, appeal_status, creator, create_time FROM x_attendance_appeal_info WHERE id = $1 AND {}",
                owner_scope(&["person_id"], "$2")
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("appeal_status")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "creator".to_string(),
                    Value::String(row.get::<_, Option<String>>("creator").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            if owned_read_row_exists(&client, "x_attendance_appeal_info", &id).await? {
                return Err(AppError::Forbidden);
            }
            // F8：同上，申诉详情空态按真实字段返回空对象。
            let empty = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(String::new())),
                ("personId".to_string(), Value::String(String::new())),
                ("status".to_string(), Value::String(String::new())),
                ("creator".to_string(), Value::String(String::new())),
            ]));
            Ok(Json(ActionResult::success(empty)))
        }
    }
}

/// POST /attendance/assemble/control/attendancedetail/analyse
pub async fn attendancedetail_analyse(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 明细核算：同族 analyse/id/{id}（require_admin_opt）、analyse/redo（require_admin）均 admin 档；
    // 按 person_id 区间批量置 analysed，本人跳过重算属越权，admin 档，门插在 pool.get() 前。
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let person_id = payload
        .get("personId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let start_date = payload
        .get("startDate")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let end_date = payload
        .get("endDate")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let result = client
        .execute(
            "UPDATE x_attendance_detail SET analysed = true, update_time = NOW() WHERE person_id = $1 AND date >= $2 AND date <= $3",
            &[&person_id, &start_date, &end_date],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "analysed".to_string(),
            Value::Number(serde_json::Number::from(result as i64)),
        )]),
    ))))
}

/// POST /attendance/assemble/control/attendancedetail/analyse/id/{id}
pub async fn attendancedetail_analyse_id_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // analyse 族是核算动作：同族 analyse/redo（按 person_id 批量置回）与 analyse/{start}/{end}
    // 都按管理员口径出，本人把自己的明细标成「已核算」等于跳过重算 ⇒ admin 档。
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_attendance_detail SET analysed = true, update_time = NOW() WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "analysed".to_string(),
                Value::Number(serde_json::Number::from(result as i64)),
            ),
        ]),
    ))))
}

/// POST /attendance/assemble/control/attendancedetail/analyse/redo
pub async fn attendancedetail_analyse_redo(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    let person_id = payload
        .get("personId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let result = client
        .execute(
            "UPDATE x_attendance_detail SET analysed = false, update_time = NOW() WHERE person_id = $1",
            &[&person_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "redone".to_string(),
            Value::Number(serde_json::Number::from(result as i64)),
        )]),
    ))))
}

/// POST /attendance/assemble/control/attendancedetail/analyse/{startDate}/{endDate}
pub async fn attendancedetail_analyse_startDate_endDate(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((start_date, end_date)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 无归属维度的批量核算：一条 SQL 覆盖日期区间内**所有人**的明细，归属档量不出来 ⇒ admin 档。
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_attendance_detail SET analysed = true, update_time = NOW() WHERE date >= $1 AND date <= $2",
            &[&start_date, &end_date],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "analysed".to_string(),
            Value::Number(serde_json::Number::from(result as i64)),
        )]),
    ))))
}

/// POST /attendance/assemble/control/attendancedetail/archive/{id}
pub async fn attendancedetail_archive_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 明细是同步/核算生成的行，封存属核算管线的管理动作 ⇒ admin 档。
    // 注意同张表的 `attendancedetail_delete` 走归属档（creator_person），一表两档并存待 o2 权威核。
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    let result = client
        .execute(
            "UPDATE x_attendance_detail SET archived = true, update_time = NOW() WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("attendance detail not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "archived".to_string(),
                Value::Number(serde_json::Number::from(result as i64)),
            ),
        ]),
    ))))
}

/// POST /attendance/assemble/control/attendancedetail/checkDetailWithPersonByCycle/{cycleYear}/{cycleMonth}
///
/// `cycle_year` / `cycle_month` 在真库为 INTEGER（迁移 101 加列），早期 handler 把路径字符串
/// 直接绑进 `WHERE cycle_year = $1` 会触发 42883（integer = text 无隐式转换）。这里按真实类型
/// 用 `i32` 绑定，消除类型不匹配；非数字路径由 axum 直接 400 拒绝。
pub async fn attendancedetail_checkDetailWithPersonByCycle_cycleYear_cycleMonth(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((cycle_year, cycle_month)): Path<(i32, i32)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 名字里的 WithPerson 在 SQL 里并不存在：整段只按 cycle_year / cycle_month 过滤，
    // 一把覆盖该周期内**所有人**的明细 ⇒ 无归属维度可量，admin 档（语义待拍见账本）。
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;

    // 兼容旧 schema：若 checked/update_time 列不存在则跳过 UPDATE
    let updated = client
        .execute(
            "UPDATE x_attendance_detail SET checked = true, update_time = NOW() WHERE cycle_year = $1 AND cycle_month = $2 AND EXISTS (SELECT 1 FROM information_schema.columns WHERE table_name = 'x_attendance_detail' AND column_name = 'checked')",
            &[&cycle_year, &cycle_month],
        )
        .await
        .unwrap_or(0);

    let count: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_attendance_detail WHERE cycle_year = $1 AND cycle_month = $2",
            &[&cycle_year, &cycle_month],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "checked".to_string(),
                Value::Number(serde_json::Number::from(updated)),
            ),
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(count)),
            ),
        ]),
    ))))
}

/// GET /attendance/assemble/control/attendancedetail/filter/list
///
/// t208：支持 query 参数 month（YYYY-MM，空/缺省不限）、page（默认 1）、
/// size（默认 20，clamp 1..=200）：SQL 真过滤真分页，count 是同一谓词的独立
/// COUNT(*)（不再是本页行数）。明细行在既有五键之后追加
/// checkInTime / checkOutTime / workHours：来源是本页 (person_id, date)
/// 对应的 H5 打卡记录（x_attendance_v2_checkin_record，一次组合 ANY 查询）。
pub async fn attendancedetail_filter_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Query(query): Query<std::collections::HashMap<String, String>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let month = query
        .get("month")
        .map(|m| m.trim())
        .unwrap_or("")
        .to_string();
    let page = query
        .get("page")
        .and_then(|v| v.trim().parse::<i64>().ok())
        .unwrap_or(1)
        .max(1);
    let size = query
        .get("size")
        .and_then(|v| v.trim().parse::<i64>().ok())
        .unwrap_or(20)
        .clamp(1, 200);
    let offset = page.saturating_sub(1).saturating_mul(size);

    let rows = client
        .query(
            "SELECT id, person_id, date, status, creator FROM x_attendance_detail \
             WHERE ($1::text IS NULL OR person_id = $1::text) \
               AND ($2 = '' OR date LIKE $2 || '%') \
             ORDER BY date DESC, id LIMIT $3 OFFSET $4",
            &[&scope, &month, &size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let count: i64 = client
        .query_one(
            "SELECT COUNT(*) AS n FROM x_attendance_detail \
             WHERE ($1::text IS NULL OR person_id = $1::text) \
               AND ($2 = '' OR date LIKE $2 || '%')",
            &[&scope, &month],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get("n");

    // t168：先把本页 person_id 批量解析成姓名（一次或两次 ANY 查询，不逐行查库）。
    let person_ids: Vec<String> = rows
        .iter()
        .map(|row| {
            row.get::<_, Option<String>>("person_id")
                .unwrap_or_default()
        })
        .collect();
    let names = resolve_person_names(&client, &person_ids).await?;

    // t208：本页 (person_id, date) 的打卡记录一次批量查出，按人+日期归并。
    // 不逐行查库；无记录的人/日期在三键上给空串/null，绝不伪造时间。
    let mut user_ids: Vec<String> = Vec::new();
    let mut dates: Vec<String> = Vec::new();
    for row in rows.iter() {
        let pid = row
            .get::<_, Option<String>>("person_id")
            .unwrap_or_default();
        let day = row.get::<_, Option<String>>("date").unwrap_or_default();
        if !pid.is_empty() && !user_ids.contains(&pid) {
            user_ids.push(pid);
        }
        if !day.is_empty() && !dates.contains(&day) {
            dates.push(day);
        }
    }
    let mut checkins: std::collections::HashMap<(String, String), Vec<(String, String)>> =
        std::collections::HashMap::new();
    if !user_ids.is_empty() && !dates.is_empty() {
        let rec_rows = client
            .query(
                "SELECT user_id, record_date_string, check_in_type, create_time \
                 FROM x_attendance_v2_checkin_record \
                 WHERE user_id = ANY($1) AND record_date_string = ANY($2)",
                &[&user_ids, &dates],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        for rec in rec_rows.iter() {
            let key = (
                rec.get::<_, Option<String>>("user_id").unwrap_or_default(),
                rec.get::<_, Option<String>>("record_date_string")
                    .unwrap_or_default(),
            );
            checkins.entry(key).or_default().push((
                rec.get::<_, Option<String>>("check_in_type")
                    .unwrap_or_default(),
                rec.get::<_, Option<String>>("create_time")
                    .unwrap_or_default(),
            ));
        }
    }

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            let person_id = row
                .get::<_, Option<String>>("person_id")
                .unwrap_or_default();
            let day = row.get::<_, Option<String>>("date").unwrap_or_default();
            let mut check_in_time = String::new();
            let mut check_out_time = String::new();
            if let Some(records) = checkins.get(&(person_id.clone(), day)) {
                for (kind, raw) in records {
                    let minute = normalize_minute_time(raw);
                    if minute.is_empty() {
                        continue;
                    }
                    if kind.eq_ignore_ascii_case("checkIn") {
                        if check_in_time.is_empty() || minute < check_in_time {
                            check_in_time = minute;
                        }
                    } else if kind.eq_ignore_ascii_case("checkOut") && minute > check_out_time {
                        check_out_time = minute;
                    }
                }
            }
            let work_hours = match (
                minutes_since_epoch(&check_in_time),
                minutes_since_epoch(&check_out_time),
            ) {
                (Some(start), Some(end)) => Value::Number(serde_json::Number::from(end - start)),
                _ => Value::Null,
            };
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "date".to_string(),
                    Value::String(row.get::<_, Option<String>>("date").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
                // t168：新键追加在既有四键之后，四键名字与取值零改动；
                // 解析不到姓名时是空串，不是 person_id。
                (
                    "personName".to_string(),
                    Value::String(names.get(&person_id).cloned().unwrap_or_default()),
                ),
                // t208：打卡时间归一化为分钟级 YYYY-MM-DD HH:MM，无记录时空串/null。
                ("checkInTime".to_string(), Value::String(check_in_time)),
                ("checkOutTime".to_string(), Value::String(check_out_time)),
                ("workHours".to_string(), work_hours),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendancedetail/filter/list/topUnit
pub async fn attendancedetail_filter_list_topUnit(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄，口径与同 crate 已交付的 filter_list / next / prev 逐字一致。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, person_id, date, status, unit_id FROM x_attendance_detail \
             WHERE unit_id IS NULL AND ($1::text IS NULL OR person_id = $1::text) ORDER BY date DESC",
            &[&scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "date".to_string(),
                    Value::String(row.get::<_, Option<String>>("date").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendancedetail/filter/list/unit
pub async fn attendancedetail_filter_list_unit(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄，口径与同 crate 已交付的 filter_list / next / prev 逐字一致。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, person_id, date, status, unit_id FROM x_attendance_detail \
             WHERE unit_id IS NOT NULL AND ($1::text IS NULL OR person_id = $1::text) ORDER BY date DESC",
            &[&scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "date".to_string(),
                    Value::String(row.get::<_, Option<String>>("date").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendancedetail/filter/list/user
pub async fn attendancedetail_filter_list_user(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄，口径与同 crate 已交付的 filter_list / next / prev 逐字一致。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, person_id, date, status FROM x_attendance_detail \
             WHERE ($1::text IS NULL OR person_id = $1::text) ORDER BY date DESC",
            &[&scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "date".to_string(),
                    Value::String(row.get::<_, Option<String>>("date").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendancedetail/filter/list/{id}/next/{count}
pub async fn attendancedetail_filter_list_id_next_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            &format!(
                "SELECT id, person_id, date, status FROM x_attendance_detail WHERE {} \
                      AND ($3::text IS NULL OR person_id = $3::text) ORDER BY {} LIMIT $2",
                keyset_next_where(&date_keyset("x_attendance_detail", DATE_COL)),
                date_keyset("x_attendance_detail", DATE_COL).order_by(false)
            ),
            &[&id, &count, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "date".to_string(),
                    Value::String(row.get::<_, Option<String>>("date").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendancedetail/filter/list/{id}/prev/{count}
pub async fn attendancedetail_filter_list_id_prev_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            &format!(
                "SELECT id, person_id, date, status FROM x_attendance_detail WHERE {} \
                      AND ($3::text IS NULL OR person_id = $3::text) ORDER BY {} LIMIT $2",
                date_keyset("x_attendance_detail", DATE_COL).predicate(false),
                date_keyset("x_attendance_detail", DATE_COL).order_by(true)
            ),
            &[&id, &count, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "date".to_string(),
                    Value::String(row.get::<_, Option<String>>("date").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendancedetail/list/persons/nonesign
pub async fn attendancedetail_list_persons_nonesign(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄，口径与同 crate 已交付的 filter_list / next / prev 逐字一致。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, person_id, date, status FROM x_attendance_detail \
             WHERE status = 'nonesign' AND ($1::text IS NULL OR person_id = $1::text) ORDER BY date DESC",
            &[&scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "date".to_string(),
                    Value::String(row.get::<_, Option<String>>("date").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendancedetail/list/{file_id}
pub async fn attendancedetail_list_file_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(file_id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄，口径与同 crate 已交付的 filter_list / next / prev 逐字一致。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, person_id, date, status FROM x_attendance_detail \
             WHERE file_id = $1 AND ($2::text IS NULL OR person_id = $2::text) ORDER BY date DESC",
            &[&file_id, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "date".to_string(),
                    Value::String(row.get::<_, Option<String>>("date").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendancedetail/mobile/filter/list/page/{page}/count/{count}
pub async fn attendancedetail_mobile_filter_list_page_page_count_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((page, count)): Path<(i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let (count, offset) = shared::response::page_window(page, count)?;
    let rows = client
        .query(
            "SELECT id, person_id, date, status FROM x_attendance_detail \
             WHERE ($3::text IS NULL OR person_id = $3::text) \
             ORDER BY date DESC LIMIT $2 OFFSET $1",
            &[&offset, &count, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "date".to_string(),
                    Value::String(row.get::<_, Option<String>>("date").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendancedetail/mobile/mobilepreview
pub async fn attendancedetail_mobile_mobilepreview(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 读权限 = 本人 OR 管理员；body `personId` 只是查询键，不能作为权限主体。
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let mut person_id = payload
        .get("personId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if person_id.is_empty() {
        person_id = sess.person_unique.clone();
    }
    shared::middleware::require_owner(&pool, &sess, &person_id).await?;
    let date = payload
        .get("date")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let row = client
        .query_opt(
            "SELECT id, person_id, date, status FROM x_attendance_detail WHERE person_id = $1 AND date = $2 LIMIT 1",
            &[&person_id, &date],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "date".to_string(),
                    Value::String(row.get::<_, Option<String>>("date").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        // F8：mobilepreview 空态按真实字段返回空对象，避免静默 null。
        None => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(String::new())),
                ("personId".to_string(), Value::String(person_id)),
                ("date".to_string(), Value::String(date)),
                ("status".to_string(), Value::String(String::new())),
            ]),
        )))),
    }
}

/// GET /attendance/assemble/control/attendancedetail/mobile/my
pub async fn attendancedetail_mobile_my(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    // 请求体的 personId 只用于识别「本人」；指向他人一律拒绝，避免冒名读他人明细。
    let payload_person = payload
        .get("personId")
        .or_else(|| payload.get("person_id"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if !payload_person.is_empty() && payload_person != actor {
        return Err(AppError::Forbidden);
    }

    let rows = client
        .query(
            "SELECT id, person_id, date, status FROM x_attendance_detail WHERE person_id = $1 ORDER BY date DESC",
            &[&actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "date".to_string(),
                    Value::String(row.get::<_, Option<String>>("date").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// POST /attendance/assemble/control/attendancedetail/mobile/recive
pub async fn attendancedetail_mobile_recive(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 写操作归属 = 会话身份（管理员可代操作）；body `personId` 不能冒充他人。
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let mut person_id = payload
        .get("personId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if person_id.is_empty() {
        person_id = sess.person_unique.clone();
    }
    shared::middleware::require_owner(&pool, &sess, &person_id).await?;
    let date = payload
        .get("date")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let result = client
        .execute(
            "UPDATE x_attendance_detail SET received = true, update_time = NOW() WHERE person_id = $1 AND date = $2",
            &[&person_id, &date],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "received".to_string(),
            Value::Number(serde_json::Number::from(result as i64)),
        )]),
    ))))
}

/// GET /attendance/assemble/control/attendancedetail/mobile/{id}
pub async fn attendancedetail_mobile_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, person_id, date, status FROM x_attendance_detail WHERE id = $1 AND {}",
                owner_scope(&["person_id"], "$2")
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "date".to_string(),
                    Value::String(row.get::<_, Option<String>>("date").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            if owned_read_row_exists(&client, "x_attendance_detail", &id).await? {
                return Err(AppError::Forbidden);
            }
            Ok(Json(ActionResult::error("attendance detail not found")))
        }
    }
}

/// POST /attendance/assemble/control/attendancedetail/recive
pub async fn attendancedetail_recive(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let id = payload
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    // R607a：按 id 查目标明细归属人；存在且有归属人时校验本人/管理员（管理员可代操作）。
    // 记录不存在或 person_id 为空时维持原语义：继续 UPDATE（n==0 → received=0），不泄露存在性。
    let owner_row = client
        .query_opt(
            "SELECT person_id FROM x_attendance_detail WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(person_id) = owner_row.and_then(|row| row.get::<_, Option<String>>("person_id")) {
        shared::middleware::require_owner(&pool, &sess, &person_id).await?;
    }

    let result = client
        .execute(
            "UPDATE x_attendance_detail SET received = true, update_time = NOW() WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "received".to_string(),
            Value::Number(serde_json::Number::from(result as i64)),
        )]),
    ))))
}

/// POST /attendance/assemble/control/attendancedetail/reciveSingle
pub async fn attendancedetail_reciveSingle(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let id = payload
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    // R607a：按 id 查目标明细归属人；存在且有归属人时校验本人/管理员（管理员可代操作）。
    // 记录不存在或 person_id 为空时维持原语义：继续 UPDATE（n==0 → received=0），不泄露存在性。
    let owner_row = client
        .query_opt(
            "SELECT person_id FROM x_attendance_detail WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(person_id) = owner_row.and_then(|row| row.get::<_, Option<String>>("person_id")) {
        shared::middleware::require_owner(&pool, &sess, &person_id).await?;
    }

    let result = client
        .execute(
            "UPDATE x_attendance_detail SET received = true, update_time = NOW() WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([(
            "received".to_string(),
            Value::Number(serde_json::Number::from(result as i64)),
        )]),
    ))))
}

/// GET /attendance/assemble/control/attendancedetail/{id}
pub async fn attendancedetail_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, person_id, date, status FROM x_attendance_detail WHERE id = $1 AND {}",
                owner_scope(&["person_id"], "$2")
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "date".to_string(),
                    Value::String(row.get::<_, Option<String>>("date").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            if owned_read_row_exists(&client, "x_attendance_detail", &id).await? {
                return Err(AppError::Forbidden);
            }
            Ok(Json(ActionResult::error("attendance detail not found")))
        }
    }
}

/// GET /attendance/assemble/control/attendanceemployeeconfig/list/all
pub async fn attendanceemployeeconfig_list_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, person_id, config_data, creator, create_time FROM x_attendance_employee_config ORDER BY create_time DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "configData".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("config_data")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendanceemployeeconfig/{id}
pub async fn attendanceemployeeconfig_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, person_id, config_data, creator, create_time FROM x_attendance_employee_config WHERE id = $1 AND {}",
                owner_scope(&["creator", "creator_person"], "$2")
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "configData".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("config_data")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            if owned_read_row_exists(&client, "x_attendance_employee_config", &id).await? {
                return Err(AppError::Forbidden);
            }
            Ok(Json(ActionResult::error("employee config not found")))
        }
    }
}

/// GET /attendance/assemble/control/attendanceschedulesetting/list/all
pub async fn attendanceschedulesetting_list_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, setting_data, creator, create_time FROM x_attendance_schedule_setting ORDER BY create_time DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "settingData".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("setting_data")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendanceschedulesetting/list/topUnit/{name}
pub async fn attendanceschedulesetting_list_topUnit_name(
    pool: Extension<Pool>,
    Path(_name): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, setting_data, creator FROM x_attendance_schedule_setting WHERE unit_id IS NULL ORDER BY create_time DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "settingData".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("setting_data")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendanceschedulesetting/list/unit/{name}
pub async fn attendanceschedulesetting_list_unit_name(
    pool: Extension<Pool>,
    Path(name): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, setting_data, creator, unit_id FROM x_attendance_schedule_setting WHERE unit_id = $1 ORDER BY create_time DESC LIMIT 100",
            &[&name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "settingData".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("setting_data")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendanceschedulesetting/{id}
pub async fn attendanceschedulesetting_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, name, setting_data, creator, create_time FROM x_attendance_schedule_setting WHERE id = $1 AND {}",
                owner_scope(&["creator", "creator_person"], "$2")
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "settingData".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("setting_data")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            if owned_read_row_exists(&client, "x_attendance_schedule_setting", &id).await? {
                return Err(AppError::Forbidden);
            }
            Ok(Json(ActionResult::error("schedule setting not found")))
        }
    }
}

/// GET /attendance/assemble/control/attendanceselfholiday/filter/list/{id}/next/{count}
///
/// t105：本端点是 keyset 游标翻页，此前无会话提取器、SQL 无人员谓词 —— 只要知道
/// 任一条 id 就能顺着游标把全库所有人的请假翻出来。现补 require_session（无会话
/// 401）并在既有 keyset 条件外叠加 `person_id = $3`，游标只能在本人的行之间移动。
///
/// 与同 crate 的 `owner_scope(&["person_id"], ...)` 口径**故意不同**：owner_scope 的
/// 实现里带 `EXISTS(... ar.name = 'admin')` 分支，会给 admin 开读全量的旁路；本端点
/// 是全库泄漏面，t105 明确要求 admin 不特赦（admin 会话只看到自己的行），因此这里
/// 用最直接的等值谓词，不引入 admin 旁路。admin 若要读全量应走管理端点（当前不存在）。
///
/// count 也不再取页长：改为同谓词（person_id）的独立 `SELECT COUNT(*)`，
/// 即「本人可见的总行数」。行形状（id / personId / holidayDate）与
/// `legacy_success(data, count, 0)` 信封一字未改。
pub async fn attendanceselfholiday_filter_list_id_next_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            &format!("SELECT id, person_id, holiday_date, reason FROM x_attendance_selfholiday WHERE {} AND person_id = $3 ORDER BY {} LIMIT $2",
            keyset_next_where(&date_keyset("x_attendance_selfholiday", HOLIDAY_DATE_COL)),
            date_keyset("x_attendance_selfholiday", HOLIDAY_DATE_COL).order_by(false)),
            &[&id, &count, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "holidayDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("holiday_date")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    // t105：count 不再取页长（`data.len()`），改为同谓词（person_id = $1）的独立
    // 计数，语义是「本人可见的总行数」。keyset 页长与游标无关，把它当 count 正是
    // 本单要修的缺陷之一（真机 list/all 用页长冒充总数）。
    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) AS total FROM x_attendance_selfholiday WHERE person_id = $1",
            &[&actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get::<_, i64>("total");
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        0,
    )))
}

/// GET /attendance/assemble/control/attendanceselfholiday/filter/list/{id}/prev/{count}
///
/// t105：与 next 同族同缺陷，补 require_session（无会话 401）+ `person_id = $3`
/// 归属谓词；keyset 反向谓词与排序一字未改，游标只能在本人的行之间移动。
/// admin 不特赦的理由见 next 端点注释（owner_scope 的 admin 旁路在此不适用）。
/// count 同 next：同谓词独立 `SELECT COUNT(*)`，不是页长。
pub async fn attendanceselfholiday_filter_list_id_prev_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            &format!("SELECT id, person_id, holiday_date, reason FROM x_attendance_selfholiday WHERE {} AND person_id = $3 ORDER BY {} LIMIT $2",
            date_keyset("x_attendance_selfholiday", HOLIDAY_DATE_COL).predicate(false),
            date_keyset("x_attendance_selfholiday", HOLIDAY_DATE_COL).order_by(true)),
            &[&id, &count, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "holidayDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("holiday_date")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    // t105：同 next —— count 取同谓词独立计数（本人可见总行数），不用页长冒充。
    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) AS total FROM x_attendance_selfholiday WHERE person_id = $1",
            &[&actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get::<_, i64>("total");
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        0,
    )))
}

/// GET /attendance/assemble/control/attendanceselfholiday/list/all
///
/// t105：本端点此前无会话提取器、SQL 无 WHERE、count 取页长 —— 任何过了全局门
/// 的调用者都能读到全库所有人的请假记录（真机 admin 会话拿到 3 行全表）。
/// 现补 require_session（无会话 401）+ `person_id = $1` 收窄到本人，
/// count 改为同谓词独立 `SELECT COUNT(*)`（不再用 `data.len()`）。
/// admin 不特赦：见 next 端点注释（owner_scope 的 admin 旁路不适用于本泄漏面）。
pub async fn attendanceselfholiday_list_all(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, person_id, holiday_date, reason, creator, create_time FROM x_attendance_selfholiday WHERE person_id = $1 ORDER BY holiday_date DESC",
            &[&actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "holidayDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("holiday_date")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "reason".to_string(),
                    Value::String(row.get::<_, Option<String>>("reason").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    // t105：count 由 `data.len() as i64` 改为同谓词独立 COUNT(*)。
    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) AS total FROM x_attendance_selfholiday WHERE person_id = $1",
            &[&actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get::<_, i64>("total");
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        0,
    )))
}

/// GET /attendance/assemble/control/attendanceselfholiday/{id}
pub async fn attendanceselfholiday_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, person_id, holiday_date, reason, creator, create_time FROM x_attendance_selfholiday WHERE id = $1 AND {}",
                owner_scope(&["person_id"], "$2")
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "holidayDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("holiday_date")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "reason".to_string(),
                    Value::String(row.get::<_, Option<String>>("reason").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            if owned_read_row_exists(&client, "x_attendance_selfholiday", &id).await? {
                return Err(AppError::Forbidden);
            }
            Ok(Json(ActionResult::error("self holiday not found")))
        }
    }
}

/// GET /attendance/assemble/control/attendancesetting/code/{code}
pub async fn attendancesetting_code_code(
    pool: Extension<Pool>,
    Path(code): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, code, name, value, creator, create_time FROM x_attendance_setting WHERE code = $1",
            &[&code],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "code".to_string(),
                    Value::String(row.get::<_, Option<String>>("code").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("setting not found"))),
    }
}

/// POST /attendance/assemble/control/attendancesetting/enable/type
pub async fn attendancesetting_enable_type(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 开关的是**全局考勤类型**（x_attendance_setting.enabled），一人一改就影响全员 ⇒ admin 档。
    require_admin_opt(&pool, session.as_deref()).await?;
    let client = shared::db::acquire(&pool).await?;
    // 该端点为 GET 无 body；字段均可选
    let payload = body.map(|Json(v)| v).unwrap_or(Value::Null);

    let code = payload
        .get("code")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let enabled = payload
        .get("enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    let result = client
        .execute(
            "UPDATE x_attendance_setting SET enabled = $1, update_time = NOW() WHERE code = $2",
            &[&enabled, &code],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if result == 0 {
        return Ok(Json(ActionResult::error("setting not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("code".to_string(), Value::String(code)),
            ("enabled".to_string(), Value::Bool(enabled)),
            (
                "updated".to_string(),
                Value::Number(serde_json::Number::from(result as i64)),
            ),
        ]),
    ))))
}

/// GET /attendance/assemble/control/attendancesetting/list/all
pub async fn attendancesetting_list_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, code, name, value, creator, create_time FROM x_attendance_setting ORDER BY create_time DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "code".to_string(),
                    Value::String(row.get::<_, Option<String>>("code").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendancesetting/{id}
pub async fn attendancesetting_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, code, name, value, creator, create_time FROM x_attendance_setting WHERE id = $1 AND {}",
                owner_scope(&["creator", "creator_person"], "$2")
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "code".to_string(),
                    Value::String(row.get::<_, Option<String>>("code").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "value".to_string(),
                    Value::String(row.get::<_, Option<String>>("value").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            if owned_read_row_exists(&client, "x_attendance_setting", &id).await? {
                return Err(AppError::Forbidden);
            }
            Ok(Json(ActionResult::error("setting not found")))
        }
    }
}

/// GET /attendance/assemble/control/attendancestatisticalcycle/cycleDetail/{year}/{month}
pub async fn attendancestatisticalcycle_cycleDetail_year_month(
    pool: Extension<Pool>,
    Path((year, month)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, COALESCE(year, cycle_year) AS year, COALESCE(month, cycle_month) AS month, \
             cycle_status, creator, create_time FROM x_attendance_statistical_cycle \
             WHERE COALESCE(year, cycle_year) = $1 AND COALESCE(month, cycle_month) = $2 LIMIT 1",
            &[&year, &month],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "year".to_string(),
                    Value::String(row.get::<_, Option<String>>("year").unwrap_or_default()),
                ),
                (
                    "month".to_string(),
                    Value::String(row.get::<_, Option<String>>("month").unwrap_or_default()),
                ),
                (
                    "cycleStatus".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("cycle_status")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("statistical cycle not found"))),
    }
}

/// GET /attendance/assemble/control/attendancestatisticalcycle/list/all
pub async fn attendancestatisticalcycle_list_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let list_sql = format!(
        "SELECT id, COALESCE(year, cycle_year) AS year, COALESCE(month, cycle_month) AS month, \
         cycle_status, creator, create_time FROM x_attendance_statistical_cycle \
         ORDER BY {} DESC NULLS LAST, {} DESC NULLS LAST, id DESC",
        shared::db::numeric_text_i32_sort_expr("COALESCE(year, cycle_year)"),
        shared::db::numeric_text_i32_sort_expr("COALESCE(month, cycle_month)"),
    );
    let rows = client
        .query(&list_sql, &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "year".to_string(),
                    Value::String(row.get::<_, Option<String>>("year").unwrap_or_default()),
                ),
                (
                    "month".to_string(),
                    Value::String(row.get::<_, Option<String>>("month").unwrap_or_default()),
                ),
                (
                    "cycleStatus".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("cycle_status")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendancestatisticalcycle/{id}
pub async fn attendancestatisticalcycle_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, COALESCE(year, cycle_year) AS year, COALESCE(month, cycle_month) AS month, \
                 cycle_status, creator, create_time FROM x_attendance_statistical_cycle WHERE id = $1 AND {}",
                owner_scope(&["creator", "creator_person"], "$2")
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "year".to_string(),
                    Value::String(row.get::<_, Option<String>>("year").unwrap_or_default()),
                ),
                (
                    "month".to_string(),
                    Value::String(row.get::<_, Option<String>>("month").unwrap_or_default()),
                ),
                (
                    "cycleStatus".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("cycle_status")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            if owned_read_row_exists(&client, "x_attendance_statistical_cycle", &id).await? {
                return Err(AppError::Forbidden);
            }
            Ok(Json(ActionResult::error("statistical cycle not found")))
        }
    }
}

/// GET /attendance/assemble/control/attendancestatisticrequirelog/list/all
pub async fn attendancestatisticrequirelog_list_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, require_type, status, creator, create_time FROM x_attendance_statistic_require_log ORDER BY create_time DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "requireType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("require_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendancestatisticrequirelog/{id}
pub async fn attendancestatisticrequirelog_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, require_type, status, creator, create_time FROM x_attendance_statistic_require_log WHERE id = $1 AND {}",
                owner_scope(&["creator", "creator_person"], "$2")
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "requireType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("require_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            if owned_read_row_exists(&client, "x_attendance_statistic_require_log", &id).await? {
                return Err(AppError::Forbidden);
            }
            Ok(Json(ActionResult::error("statistic require log not found")))
        }
    }
}

/// GET /attendance/assemble/control/attendanceworkdayconfig/filter
pub async fn attendanceworkdayconfig_filter(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：配置类表无 person 归属列，只补会话门（不加人员谓词，加了会查空）。
    let _session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let start_date = payload
        .get("startDate")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let end_date = payload
        .get("endDate")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let rows = client
        .query(
            "SELECT id, work_date, is_workday, creator FROM x_attendance_workday_config WHERE work_date >= $1 AND work_date <= $2 ORDER BY work_date ASC",
            &[&start_date, &end_date],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "workDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("work_date")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "isWorkday".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("is_workday").unwrap_or(false)),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendanceworkdayconfig/list/all
pub async fn attendanceworkdayconfig_list_all(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：配置类表无 person 归属列，只补会话门（不加人员谓词，加了会查空）。
    let _session = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, work_date, is_workday, creator, create_time FROM x_attendance_workday_config ORDER BY work_date DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "workDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("work_date")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "isWorkday".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("is_workday").unwrap_or(false)),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/attendanceworkdayconfig/{id}
pub async fn attendanceworkdayconfig_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, work_date, is_workday, creator, create_time FROM x_attendance_workday_config WHERE id = $1 AND {}",
                owner_scope(&["creator", "creator_person"], "$2")
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "workDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("work_date")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "isWorkday".to_string(),
                    Value::Bool(row.get::<_, Option<bool>>("is_workday").unwrap_or(false)),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            if owned_read_row_exists(&client, "x_attendance_workday_config", &id).await? {
                return Err(AppError::Forbidden);
            }
            Ok(Json(ActionResult::error("workday config not found")))
        }
    }
}

/// GET /attendance/assemble/control/selfholidaysimple/docId/{docId}
///
/// t105：同族泄漏面 —— 此前按 doc_id 取行，无会话、无归属，知道 docId 就能读他人
/// 请假。补 require_session（无会话 401）与 `person_id = $2`；admin 不特赦
/// （理由见 attendanceselfholiday_filter_list_id_next_count 的注释）。
pub async fn selfholidaysimple_docId_docId(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(doc_id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, person_id, holiday_date, reason FROM x_attendance_selfholiday WHERE doc_id = $1 AND person_id = $2 LIMIT 1",
            &[&doc_id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "holidayDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("holiday_date")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "reason".to_string(),
                    Value::String(row.get::<_, Option<String>>("reason").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("self holiday not found"))),
    }
}

/// POST/GET /attendance/assemble/control/statistic/do
///
/// 统计投影（t14）：13 条 statisticshow 读端全部查 `x_attendance_statisticshow`，
/// 而本函数此前只写 `x_attendance_statistic`（全仓零 SELECT）⇒ 前端「统计展示」恒为 0 行。
/// 现按 `x_attendance_detail` 的真实明细投影：一行明细 → 一行投影（id = 'sh-' || detail.id），
/// person_id/work_date/status/unit_id 直接取明细列；year 取日期前四位，month 存未补零的数字文本
/// （O33 读端用 KeyColumn::numeric_text 排序，等式读端由前端传未补零月份）。
/// 幂等三句：源明细已删的投影行清掉、已有行刷新、缺失行补齐。
pub async fn statistic_do(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;
    // 该端点为 GET 无 body；字段均可选，缺省空串
    let payload = body.map(|Json(v)| v).unwrap_or(Value::Null);

    let person_id = payload
        .get("personId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let year = payload
        .get("year")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let month = payload
        .get("month")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    if !year.is_empty() && (year.len() != 4 || !year.chars().all(|c| c.is_ascii_digit())) {
        return Err(AppError::BadRequest("year must be yyyy".to_string()));
    }
    if !month.is_empty() {
        let m: u32 = month
            .parse()
            .map_err(|_| AppError::BadRequest("month must be 1-12".to_string()))?;
        if !(1..=12).contains(&m) {
            return Err(AppError::BadRequest("month must be 1-12".to_string()));
        }
    }

    // `x_attendance_statistic` 只有 `id` 主键（无 (person_id,year,month) 唯一索引），
    // 旧 SQL 的 `ON CONFLICT (person_id, year, month)` → E42P10，且未写 NOT NULL 的 id。
    // 改为确定性 id（同键同值）+ `ON CONFLICT (id)`；`create_time/update_time` 是 text，
    // 必须 `NOW()::text`（timestamptz 不能隐式赋给 text）。
    // 三键齐全才落汇总表：空键会写出 id="--" 的垃圾行。
    let mut statistic_rows = 0u64;
    if !person_id.is_empty() && !year.is_empty() && !month.is_empty() {
        let id = format!("{}-{}-{}", person_id, year, month);
        statistic_rows = client
            .execute(
                "INSERT INTO x_attendance_statistic (id, person_id, year, month, create_time, update_time) \
                 VALUES ($1, $2, $3, $4, NOW()::text, NOW()::text) \
                 ON CONFLICT (id) DO UPDATE SET update_time = NOW()::text",
                &[&id, &person_id, &year, &month],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }

    // ① 源明细已不存在的投影行（只清本函数生成的 sh- 行，不碰其他来源）
    client
        .execute(
            "DELETE FROM x_attendance_statisticshow s \
             WHERE left(s.id, 3) = 'sh-' \
               AND NOT EXISTS (SELECT 1 FROM x_attendance_detail d WHERE d.id IS NOT NULL AND s.id = 'sh-' || d.id)",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    // 过滤口径与 payload 一致：空串不过滤。
    // month 存未补零数字文本：读端 KeySet 用 KeyColumn::numeric_text("month") 排序，
    // /unit|topUnit|person/{name}/{year}/{month} 等式读端由前端传未补零月份（如 "8"）。
    let scope = "AND ($1 = '' OR d.person_id = $1) \
                 AND ($2 = '' OR SUBSTRING(d.date FROM 1 FOR 4) = $2) \
                 AND ($3 = '' OR split_part(d.date, '-', 2)::int = $3::int)";

    // ② 已有投影行按明细刷新（明细的 status/unit_id/date 变更后投影跟随）
    let updated = client
        .execute(
            &format!(
                "UPDATE x_attendance_statisticshow s \
                 SET person_id = d.person_id, \
                     year = SUBSTRING(d.date FROM 1 FOR 4), \
                     month = (split_part(d.date, '-', 2)::int)::text, \
                     work_date = d.date, \
                     status = d.status, \
                     unit_id = d.unit_id, \
                     update_time = NOW()::text \
                 FROM x_attendance_detail d \
                 WHERE d.id IS NOT NULL AND split_part(d.date, '-', 2) ~ '^[0-9][0-9]$' AND s.id = 'sh-' || d.id {scope}",
            ),
            &[&person_id, &year, &month],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    // ③ 缺失投影行补齐
    let projected = client
        .execute(
            &format!(
                "INSERT INTO x_attendance_statisticshow \
                     (id, person_id, year, month, work_date, status, unit_id, create_time, update_time) \
                 SELECT 'sh-' || d.id, d.person_id, SUBSTRING(d.date FROM 1 FOR 4), \
                        (split_part(d.date, '-', 2)::int)::text, d.date, d.status, d.unit_id, \
                        NOW()::text, NOW()::text \
                 FROM x_attendance_detail d \
                 WHERE d.id IS NOT NULL AND split_part(d.date, '-', 2) ~ '^[0-9][0-9]$' {scope} \
                   AND NOT EXISTS (SELECT 1 FROM x_attendance_statisticshow s WHERE s.id = 'sh-' || d.id)",
            ),
            &[&person_id, &year, &month],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "done".to_string(),
                Value::Number(serde_json::Number::from(statistic_rows as i64)),
            ),
            (
                "updated".to_string(),
                Value::Number(serde_json::Number::from(updated as i64)),
            ),
            (
                "projected".to_string(),
                Value::Number(serde_json::Number::from(projected as i64)),
            ),
        ]),
    ))))
}

/// GET /attendance/assemble/control/statisticshow/filter/personMonth/list/{id}/next/{count}
pub async fn statisticshow_filter_personMonth_list_id_next_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。保留原 keyset 谓词（游标只能在本人行之间前进/后退），
    // 仅在 WHERE 末尾 AND 上 person_id 归属，scope 占位 $3（$1=游标、$2=LIMIT）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            // 这张表同时存月统计与日统计（日行只有 work_date）：月端点只取月族，
            // 即「有年月」或「没有 work_date」的行，避免把纯日行混进 personMonth。
            &format!("SELECT id, person_id, year, month, status FROM x_attendance_statisticshow WHERE (year IS NOT NULL OR month IS NOT NULL OR work_date IS NULL) AND {} AND ($3::text IS NULL OR person_id = $3::text) ORDER BY {} LIMIT $2",
                keyset_next_where(&month_keyset("x_attendance_statisticshow")),
                month_keyset("x_attendance_statisticshow").order_by(false)),
            &[&id, &count, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "year".to_string(),
                    Value::String(row.get::<_, Option<String>>("year").unwrap_or_default()),
                ),
                (
                    "month".to_string(),
                    Value::String(row.get::<_, Option<String>>("month").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/filter/personMonth/list/{id}/prev/{count}
pub async fn statisticshow_filter_personMonth_list_id_prev_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。保留原 keyset 谓词（游标只能在本人行之间前进/后退），
    // 仅在 WHERE 末尾 AND 上 person_id 归属，scope 占位 $3（$1=游标、$2=LIMIT）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let mut rows = client
        .query(
            &format!("SELECT id, person_id, year, month, status FROM x_attendance_statisticshow WHERE (year IS NOT NULL OR month IS NOT NULL OR work_date IS NULL) AND {} AND ($3::text IS NULL OR person_id = $3::text) ORDER BY {} LIMIT $2",
                month_keyset("x_attendance_statisticshow").predicate(false),
                month_keyset("x_attendance_statisticshow").order_by(true)),
            &[&id, &count, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    // prev 取「游标之前最近一页」，查询按反向键取窗口，这里还原显示顺序。
    rows.reverse();

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "year".to_string(),
                    Value::String(row.get::<_, Option<String>>("year").unwrap_or_default()),
                ),
                (
                    "month".to_string(),
                    Value::String(row.get::<_, Option<String>>("month").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/filter/topUnitDay/list/{id}/next/{count}
pub async fn statisticshow_filter_topUnitDay_list_id_next_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。保留原 keyset 谓词（游标只能在本人行之间前进/后退），
    // 仅在 WHERE 末尾 AND 上 person_id 归属，scope 占位 $3（$1=游标、$2=LIMIT）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            &format!("SELECT id, unit_id, work_date, status FROM x_attendance_statisticshow WHERE unit_id IS NULL AND {} AND ($3::text IS NULL OR person_id = $3::text) ORDER BY {} LIMIT $2",
                keyset_next_where(&date_keyset("x_attendance_statisticshow", WORK_DATE_COL)),
                date_keyset("x_attendance_statisticshow", WORK_DATE_COL).order_by(false)),
            &[&id, &count, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "workDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("work_date")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/filter/topUnitDay/list/{id}/prev/{count}
pub async fn statisticshow_filter_topUnitDay_list_id_prev_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。保留原 keyset 谓词（游标只能在本人行之间前进/后退），
    // 仅在 WHERE 末尾 AND 上 person_id 归属，scope 占位 $3（$1=游标、$2=LIMIT）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            &format!("SELECT id, unit_id, work_date, status FROM x_attendance_statisticshow WHERE unit_id IS NULL AND {} AND ($3::text IS NULL OR person_id = $3::text) ORDER BY {} LIMIT $2",
                date_keyset("x_attendance_statisticshow", WORK_DATE_COL).predicate(false),
                date_keyset("x_attendance_statisticshow", WORK_DATE_COL).order_by(true)),
            &[&id, &count, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "workDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("work_date")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/filter/topUnitMonth/list/{id}/next/{count}
pub async fn statisticshow_filter_topUnitMonth_list_id_next_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。保留原 keyset 谓词（游标只能在本人行之间前进/后退），
    // 仅在 WHERE 末尾 AND 上 person_id 归属，scope 占位 $3（$1=游标、$2=LIMIT）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            &format!("SELECT id, unit_id, year, month, status FROM x_attendance_statisticshow WHERE unit_id IS NULL AND {} AND ($3::text IS NULL OR person_id = $3::text) ORDER BY {} LIMIT $2",
                keyset_next_where(&month_keyset("x_attendance_statisticshow")),
                month_keyset("x_attendance_statisticshow").order_by(false)),
            &[&id, &count, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "year".to_string(),
                    Value::String(row.get::<_, Option<String>>("year").unwrap_or_default()),
                ),
                (
                    "month".to_string(),
                    Value::String(row.get::<_, Option<String>>("month").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/filter/topUnitMonth/list/{id}/prev/{count}
pub async fn statisticshow_filter_topUnitMonth_list_id_prev_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。保留原 keyset 谓词（游标只能在本人行之间前进/后退），
    // 仅在 WHERE 末尾 AND 上 person_id 归属，scope 占位 $3（$1=游标、$2=LIMIT）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let mut rows = client
        .query(
            &format!("SELECT id, unit_id, year, month, status FROM x_attendance_statisticshow WHERE unit_id IS NULL AND {} AND ($3::text IS NULL OR person_id = $3::text) ORDER BY {} LIMIT $2",
                month_keyset("x_attendance_statisticshow").predicate(false),
                month_keyset("x_attendance_statisticshow").order_by(true)),
            &[&id, &count, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    // prev 取「游标之前最近一页」，查询按反向键取窗口，这里还原显示顺序。
    rows.reverse();

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "year".to_string(),
                    Value::String(row.get::<_, Option<String>>("year").unwrap_or_default()),
                ),
                (
                    "month".to_string(),
                    Value::String(row.get::<_, Option<String>>("month").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/filter/unitDay/list/{id}/next/{count}
pub async fn statisticshow_filter_unitDay_list_id_next_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。保留原 keyset 谓词（游标只能在本人行之间前进/后退），
    // 仅在 WHERE 末尾 AND 上 person_id 归属，scope 占位 $3（$1=游标、$2=LIMIT）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            &format!("SELECT id, unit_id, work_date, status FROM x_attendance_statisticshow WHERE unit_id IS NOT NULL AND {} AND ($3::text IS NULL OR person_id = $3::text) ORDER BY {} LIMIT $2",
                keyset_next_where(&date_keyset("x_attendance_statisticshow", WORK_DATE_COL)),
                date_keyset("x_attendance_statisticshow", WORK_DATE_COL).order_by(false)),
            &[&id, &count, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "workDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("work_date")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/filter/unitDay/list/{id}/prev/{count}
pub async fn statisticshow_filter_unitDay_list_id_prev_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。保留原 keyset 谓词（游标只能在本人行之间前进/后退），
    // 仅在 WHERE 末尾 AND 上 person_id 归属，scope 占位 $3（$1=游标、$2=LIMIT）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            &format!("SELECT id, unit_id, work_date, status FROM x_attendance_statisticshow WHERE unit_id IS NOT NULL AND {} AND ($3::text IS NULL OR person_id = $3::text) ORDER BY {} LIMIT $2",
                date_keyset("x_attendance_statisticshow", WORK_DATE_COL).predicate(false),
                date_keyset("x_attendance_statisticshow", WORK_DATE_COL).order_by(true)),
            &[&id, &count, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "workDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("work_date")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/filter/unitMonth/list/{id}/next/{count}
pub async fn statisticshow_filter_unitMonth_list_id_next_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。保留原 keyset 谓词（游标只能在本人行之间前进/后退），
    // 仅在 WHERE 末尾 AND 上 person_id 归属，scope 占位 $3（$1=游标、$2=LIMIT）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            &format!("SELECT id, unit_id, year, month, status FROM x_attendance_statisticshow WHERE unit_id IS NOT NULL AND {} AND ($3::text IS NULL OR person_id = $3::text) ORDER BY {} LIMIT $2",
                keyset_next_where(&month_keyset("x_attendance_statisticshow")),
                month_keyset("x_attendance_statisticshow").order_by(false)),
            &[&id, &count, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "year".to_string(),
                    Value::String(row.get::<_, Option<String>>("year").unwrap_or_default()),
                ),
                (
                    "month".to_string(),
                    Value::String(row.get::<_, Option<String>>("month").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/filter/unitMonth/list/{id}/prev/{count}
pub async fn statisticshow_filter_unitMonth_list_id_prev_count(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((id, count)): Path<(String, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。保留原 keyset 谓词（游标只能在本人行之间前进/后退），
    // 仅在 WHERE 末尾 AND 上 person_id 归属，scope 占位 $3（$1=游标、$2=LIMIT）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let mut rows = client
        .query(
            &format!("SELECT id, unit_id, year, month, status FROM x_attendance_statisticshow WHERE unit_id IS NOT NULL AND {} AND ($3::text IS NULL OR person_id = $3::text) ORDER BY {} LIMIT $2",
                month_keyset("x_attendance_statisticshow").predicate(false),
                month_keyset("x_attendance_statisticshow").order_by(true)),
            &[&id, &count, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    // prev 取「游标之前最近一页」，查询按反向键取窗口，这里还原显示顺序。
    rows.reverse();

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "year".to_string(),
                    Value::String(row.get::<_, Option<String>>("year").unwrap_or_default()),
                ),
                (
                    "month".to_string(),
                    Value::String(row.get::<_, Option<String>>("month").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/person/{name}/{year}/{month}
pub async fn statisticshow_person_name_year_month(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((name, year, month)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。scope 进 WHERE 之后再按原业务键查；
    // 命中不到时仍回原 statisticshow not found（不改 403，避免存在性泄露）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, person_id, year, month, status FROM x_attendance_statisticshow WHERE person_id = $1 AND year = $2 AND month = $3 AND ($4::text IS NULL OR person_id = $4::text) LIMIT 1",
            &[&name, &year, &month, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "year".to_string(),
                    Value::String(row.get::<_, Option<String>>("year").unwrap_or_default()),
                ),
                (
                    "month".to_string(),
                    Value::String(row.get::<_, Option<String>>("month").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("statisticshow not found"))),
    }
}

/// GET /attendance/assemble/control/statisticshow/persons/unit/subnested/{name}/{year}/{month}
pub async fn statisticshow_persons_unit_subnested_name_year_month(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((name, year, month)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。scope 进 WHERE 之后再按原业务键查；
    // 命中不到时仍回原 statisticshow not found（不改 403，避免存在性泄露）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, person_id, unit_id, year, month, status FROM x_attendance_statisticshow WHERE unit_id = $1 AND year = $2 AND month = $3 AND ($4::text IS NULL OR person_id = $4::text) ORDER BY person_id ASC",
            &[&name, &year, &month, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/persons/unit/{name}/{year}/{month}
pub async fn statisticshow_persons_unit_name_year_month(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((name, year, month)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。scope 进 WHERE 之后再按原业务键查；
    // 命中不到时仍回原 statisticshow not found（不改 403，避免存在性泄露）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, person_id, unit_id, year, month, status FROM x_attendance_statisticshow WHERE unit_id = $1 AND year = $2 AND month = $3 AND ($4::text IS NULL OR person_id = $4::text) ORDER BY person_id ASC",
            &[&name, &year, &month, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/topUnit/day/{name}/{year}/{month}
pub async fn statisticshow_topUnit_day_name_year_month(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((_name, year, month)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。scope 进 WHERE 之后再按原业务键查；
    // 命中不到时仍回原 statisticshow not found（不改 403，避免存在性泄露）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, unit_id, work_date, status FROM x_attendance_statisticshow WHERE unit_id IS NULL AND year = $1 AND month = $2 AND ($3::text IS NULL OR person_id = $3::text) ORDER BY work_date ASC",
            &[&year, &month, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "workDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("work_date")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/topUnit/{name}/{year}/{month}
pub async fn statisticshow_topUnit_name_year_month(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((_name, year, month)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。scope 进 WHERE 之后再按原业务键查；
    // 命中不到时仍回原 statisticshow not found（不改 403，避免存在性泄露）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, unit_id, year, month, status FROM x_attendance_statisticshow WHERE unit_id IS NULL AND year = $1 AND month = $2 AND ($3::text IS NULL OR person_id = $3::text)",
            &[&year, &month, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "year".to_string(),
                    Value::String(row.get::<_, Option<String>>("year").unwrap_or_default()),
                ),
                (
                    "month".to_string(),
                    Value::String(row.get::<_, Option<String>>("month").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/unit/day/topUnit/{name}/{date}
pub async fn statisticshow_unit_day_topUnit_name_date(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((name, date)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。scope 进 WHERE 之后再按原业务键查；
    // 命中不到时仍回原 statisticshow not found（不改 403，避免存在性泄露）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, unit_id, work_date, status FROM x_attendance_statisticshow WHERE unit_id = $1 AND work_date = $2 AND unit_id IS NOT NULL AND ($3::text IS NULL OR person_id = $3::text) LIMIT 100",
            &[&name, &date, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "workDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("work_date")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/unit/day/{name}/{date}
pub async fn statisticshow_unit_day_name_date(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((name, date)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。scope 进 WHERE 之后再按原业务键查；
    // 命中不到时仍回原 statisticshow not found（不改 403，避免存在性泄露）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, unit_id, work_date, status FROM x_attendance_statisticshow WHERE unit_id = $1 AND work_date = $2 AND ($3::text IS NULL OR person_id = $3::text) ORDER BY work_date ASC LIMIT 100",
            &[&name, &date, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "workDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("work_date")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/unit/day/{name}/{year}/{month}
pub async fn statisticshow_unit_day_name_year_month(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((name, year, month)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。scope 进 WHERE 之后再按原业务键查；
    // 命中不到时仍回原 statisticshow not found（不改 403，避免存在性泄露）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, unit_id, work_date, status FROM x_attendance_statisticshow WHERE unit_id = $1 AND year = $2 AND month = $3 AND ($4::text IS NULL OR person_id = $4::text) ORDER BY work_date ASC LIMIT 100",
            &[&name, &year, &month, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "workDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("work_date")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/unit/subnested/{name}/{year}/{month}
pub async fn statisticshow_unit_subnested_name_year_month(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((name, year, month)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。scope 进 WHERE 之后再按原业务键查；
    // 命中不到时仍回原 statisticshow not found（不改 403，避免存在性泄露）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, person_id, unit_id, year, month, status FROM x_attendance_statisticshow WHERE unit_id = $1 AND year = $2 AND month = $3 AND ($4::text IS NULL OR person_id = $4::text) ORDER BY person_id ASC",
            &[&name, &year, &month, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/unit/sum/{name}/{year}/{month}
pub async fn statisticshow_unit_sum_name_year_month(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((name, year, month)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。scope 进 WHERE 之后再按原业务键查；
    // 命中不到时仍回原 statisticshow not found（不改 403，避免存在性泄露）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, unit_id, year, month, order_number FROM x_attendance_statisticshow WHERE unit_id = $1 AND year = $2 AND month = $3 AND ($4::text IS NULL OR person_id = $4::text) LIMIT 1",
            &[&name, &year, &month, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "year".to_string(),
                    Value::String(row.get::<_, Option<String>>("year").unwrap_or_default()),
                ),
                (
                    "month".to_string(),
                    Value::String(row.get::<_, Option<String>>("month").unwrap_or_default()),
                ),
                (
                    "orderNumber".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("order_number").unwrap_or(0),
                    )),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            // 既有契约返回空对象 {}，而非 null
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::new(),
            ))))
        }
    }
}

/// GET /attendance/assemble/control/statisticshow/unit/topUnit/{name}/{year}/{month}
pub async fn statisticshow_unit_topUnit_name_year_month(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((name, year, month)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。scope 进 WHERE 之后再按原业务键查；
    // 命中不到时仍回原 statisticshow not found（不改 403，避免存在性泄露）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, unit_id, year, month, status FROM x_attendance_statisticshow WHERE unit_id = $1 AND year = $2 AND month = $3 AND ($4::text IS NULL OR person_id = $4::text) ORDER BY year DESC, month DESC LIMIT 100",
            &[&name, &year, &month, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "year".to_string(),
                    Value::String(row.get::<_, Option<String>>("year").unwrap_or_default()),
                ),
                (
                    "month".to_string(),
                    Value::String(row.get::<_, Option<String>>("month").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/statisticshow/unit/{name}/{year}/{month}
pub async fn statisticshow_unit_name_year_month(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((name, year, month)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。scope 进 WHERE 之后再按原业务键查；
    // 命中不到时仍回原 statisticshow not found（不改 403，避免存在性泄露）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, unit_id, year, month, status FROM x_attendance_statisticshow WHERE unit_id = $1 AND year = $2 AND month = $3 AND ($4::text IS NULL OR person_id = $4::text) ORDER BY year DESC, month DESC LIMIT 100",
            &[&name, &year, &month, &scope],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "unitId".to_string(),
                    Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
                ),
                (
                    "year".to_string(),
                    Value::String(row.get::<_, Option<String>>("year").unwrap_or_default()),
                ),
                (
                    "month".to_string(),
                    Value::String(row.get::<_, Option<String>>("month").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/uuid/random
pub async fn uuid_random() -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::success(Value::Array(vec![
        Value::String(uuid::Uuid::new_v4().to_string()),
    ]))))
}

/// GET /attendance/assemble/control/workplace/list/all
pub async fn workplace_list_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, address, creator, create_time FROM x_attendance_workplace ORDER BY create_time DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "address".to_string(),
                    Value::String(row.get::<_, Option<String>>("address").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// GET /attendance/assemble/control/workplace/{id}
pub async fn workplace_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, name, address, creator, create_time FROM x_attendance_workplace WHERE id = $1 AND {}",
                owner_scope(&["creator", "creator_person"], "$2")
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "name".to_string(),
                    Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
                ),
                (
                    "address".to_string(),
                    Value::String(row.get::<_, Option<String>>("address").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            if owned_read_row_exists(&client, "x_attendance_workplace", &id).await? {
                return Err(AppError::Forbidden);
            }
            Ok(Json(ActionResult::error("workplace not found")))
        }
    }
}

// ════════════════════════════════════════════════════════════════════
// plan002 U2 — 契约对齐缺口端点
//
// 写操作遵循 require_owner / is_admin 权限模式
// （docs/solutions/security-issues/idor-vulnerability-write-handlers.md）：
//   - 管理资源（admin/setting/cycle/workdayconfig/workplace/v2 group/shift/config）
//     写与删一律 is_admin 门禁；
//   - 个人资源（selfholiday/appeal/detail/leave）creator_person 取自会话、
//     不可信请求体，删除/更新前 require_owner 校验。
// ════════════════════════════════════════════════════════════════════

/// 管理类写操作门禁：非 admin 返回 Forbidden。
async fn require_admin(pool: &Pool, session: &shared::session::Session) -> Result<(), AppError> {
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// 管理写操作门禁（可选会话版）：无会话返回 Unauthorized，非 admin 返回 Forbidden。
///
/// 用 Option 而不是裸 `Extension<Session>`，是为了让「门插在读库之前」这件事能离线作证：
/// 这些 GET 写面由路由层要求已认证，生产中会话不会缺；裸扩展缺失时 axum 回 500，
/// 既分不清「没门」和「门插错位置」，也没法用连不上库的 pool 跑哨兵臂。
async fn require_admin_opt(
    pool: &Pool,
    session: Option<&shared::session::Session>,
) -> Result<(), AppError> {
    let session = session.ok_or(AppError::Unauthorized)?;
    require_admin(pool, session).await
}

fn json_str(payload: &Value, key: &str) -> String {
    payload
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

fn json_opt_str(payload: &Value, key: &str) -> Option<String> {
    payload
        .get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

fn json_join(payload: &Value, key: &str) -> String {
    payload
        .get(key)
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str())
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default()
}

fn json_page(page: i64, size: i64) -> Result<(i64, i64), AppError> {
    if page < 1 || !(1..=500).contains(&size) {
        return Err(AppError::BadRequest(
            "page must be >= 1 and size in 1..=500".to_string(),
        ));
    }
    Ok((size, (page - 1).saturating_mul(size)))
}

/// 管理表按 id 删除：先 admin 门禁，再执行真实 DELETE。
async fn delete_admin_record(
    pool: &Pool,
    table: &'static str,
    id: &str,
    session: &shared::session::Session,
    label: &'static str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(pool, session).await?;

    let client = shared::db::acquire(pool).await?;
    let n = client
        .execute(&format!("DELETE FROM {} WHERE id = $1", table), &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if n == 0 {
        return Ok(Json(ActionResult::error(format!("{} not found", label))));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id.to_string())),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// 个人表按 id 删除：先取 creator_person 走 require_owner，再执行真实 DELETE。
async fn delete_owned_record(
    pool: &Pool,
    table: &'static str,
    id: &str,
    session: &shared::session::Session,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            &format!("SELECT creator_person FROM {} WHERE id = $1", table),
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let Some(row) = row else {
        return Ok(Json(ActionResult::error("record not found")));
    };

    let owner: String = row
        .get::<_, Option<String>>("creator_person")
        .unwrap_or_default();
    shared::middleware::require_owner(pool, session, &owner).await?;

    let n = client
        .execute(&format!("DELETE FROM {} WHERE id = $1", table), &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if n == 0 {
        return Ok(Json(ActionResult::error("record not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id.to_string())),
            ("deleted".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ── legacy POST 创建（9 个，全部真实 INSERT 现有表） ─────────────────

/// POST /attendance/assemble/control/attendanceadmin
pub async fn attendanceadmin_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    require_admin(&pool, &session).await?;

    let admin_name = json_str(&payload, "adminName");
    let person_id = json_str(&payload, "personId");
    let unit_id = json_str(&payload, "unitId");
    let unit_name = json_str(&payload, "unitName");
    let admin_level = payload
        .get("adminLevel")
        .and_then(|v| v.as_str())
        .unwrap_or("admin")
        .to_string();

    if admin_name.is_empty() && person_id.is_empty() {
        return Err(AppError::BadRequest(
            "adminName or personId is required".to_string(),
        ));
    }

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_attendance_admin (id, admin_name, admin_level, person_id, unit_id, unit_name, creator, creator_person, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $7, NOW(), NOW())",
            &[&id, &admin_name, &admin_level, &person_id, &unit_id, &unit_name, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("adminName".to_string(), Value::String(admin_name)),
            ("personId".to_string(), Value::String(person_id)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// POST /attendance/assemble/control/attendanceemployeeconfig
pub async fn attendanceemployeeconfig_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    require_admin(&pool, &session).await?;

    let top_unit_name = json_opt_str(&payload, "topUnitName");
    let unit_name = json_opt_str(&payload, "unitName");
    let employee_name = json_str(&payload, "employeeName");
    let employee_number = json_opt_str(&payload, "employeeNumber");
    let config_type = json_opt_str(&payload, "configType");
    let person_id = json_opt_str(&payload, "personId");

    if employee_name.is_empty() {
        return Err(AppError::BadRequest("employeeName is required".to_string()));
    }

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_attendance_employee_config (id, top_unit_name, unit_name, employee_name, employee_number, config_type, person_id, creator_person, creator, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW(), NOW())",
            &[&id, &top_unit_name, &unit_name, &employee_name, &employee_number, &config_type, &person_id, &session.person_unique, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("employeeName".to_string(), Value::String(employee_name)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// POST /attendance/assemble/control/attendanceschedulesetting
pub async fn attendanceschedulesetting_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    require_admin(&pool, &session).await?;

    let name = json_str(&payload, "name");
    let setting_data = match payload.get("settingData") {
        Some(v) => v.to_string(),
        None => "{}".to_string(),
    };
    let unit_id = json_opt_str(&payload, "unitId");

    if name.is_empty() {
        return Err(AppError::BadRequest("name is required".to_string()));
    }

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_attendance_schedule_setting (id, name, setting_data, unit_id, creator_person, creator, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, $6, NOW(), NOW())",
            &[&id, &name, &setting_data, &unit_id, &session.person_unique, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// POST /attendance/assemble/control/attendanceselfholiday
pub async fn attendanceselfholiday_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let mut person_id = json_str(&payload, "personId");
    if person_id.is_empty() {
        person_id = session.person_unique.clone();
    }
    // 非本人提交需 admin 权限（IDOR：不允许替他人建记录）
    if person_id != session.person_unique {
        require_admin(&pool, &session).await?;
    }

    let holiday_date = json_str(&payload, "holidayDate");
    let reason = json_opt_str(&payload, "reason");

    if holiday_date.is_empty() {
        return Err(AppError::BadRequest("holidayDate is required".to_string()));
    }

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_attendance_selfholiday (id, person_id, holiday_date, reason, creator_person, creator, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, $6, NOW(), NOW())",
            &[&id, &person_id, &holiday_date, &reason, &session.person_unique, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("personId".to_string(), Value::String(person_id)),
            ("holidayDate".to_string(), Value::String(holiday_date)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// POST /attendance/assemble/control/attendancedetail
pub async fn attendancedetail_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let mut person_id = json_str(&payload, "personId");
    if person_id.is_empty() {
        person_id = session.person_unique.clone();
    }
    if person_id != session.person_unique {
        require_admin(&pool, &session).await?;
    }

    let date = json_str(&payload, "date");
    let status = payload
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("normal")
        .to_string();
    let unit_id = json_opt_str(&payload, "unitId");

    if date.is_empty() {
        return Err(AppError::BadRequest("date is required".to_string()));
    }

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_attendance_detail (id, person_id, date, status, unit_id, creator_person, creator, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, NOW(), NOW())",
            &[&id, &person_id, &date, &status, &unit_id, &session.person_unique, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("personId".to_string(), Value::String(person_id)),
            ("date".to_string(), Value::String(date)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// POST /attendance/assemble/control/selfholidaysimple
pub async fn selfholidaysimple_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let mut person_id = json_str(&payload, "personId");
    if person_id.is_empty() {
        person_id = session.person_unique.clone();
    }
    if person_id != session.person_unique {
        require_admin(&pool, &session).await?;
    }

    let holiday_date = json_str(&payload, "holidayDate");
    let reason = json_opt_str(&payload, "reason");

    if holiday_date.is_empty() {
        return Err(AppError::BadRequest("holidayDate is required".to_string()));
    }

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_attendance_selfholiday (id, person_id, holiday_date, reason, creator_person, creator, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, $6, NOW(), NOW())",
            &[&id, &person_id, &holiday_date, &reason, &session.person_unique, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id.clone())),
            ("docId".to_string(), Value::String(id)),
            ("personId".to_string(), Value::String(person_id)),
            ("holidayDate".to_string(), Value::String(holiday_date)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// POST /attendance/assemble/control/attendancesetting
pub async fn attendancesetting_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    require_admin(&pool, &session).await?;

    let code = json_str(&payload, "code");
    let name = json_opt_str(&payload, "name");
    let value = json_opt_str(&payload, "value");

    if code.is_empty() {
        return Err(AppError::BadRequest("code is required".to_string()));
    }

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_attendance_setting (id, code, name, value, creator_person, creator, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, $6, NOW(), NOW())",
            &[&id, &code, &name, &value, &session.person_unique, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("code".to_string(), Value::String(code)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// POST /attendance/assemble/control/attendancestatisticalcycle
pub async fn attendancestatisticalcycle_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    require_admin(&pool, &session).await?;

    let top_unit_name = json_opt_str(&payload, "topUnitName");
    let unit_name = json_opt_str(&payload, "unitName");
    let cycle_year = json_opt_str(&payload, "cycleYear");
    let cycle_month = json_opt_str(&payload, "cycleMonth");

    if cycle_year.is_none() || cycle_month.is_none() {
        return Err(AppError::BadRequest(
            "cycleYear and cycleMonth are required".to_string(),
        ));
    }

    let description = json_opt_str(&payload, "description");
    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_attendance_statistical_cycle (id, top_unit_name, unit_name, cycle_year, cycle_month, year, month, description, creator_person, creator, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, $4, $5, $6, $7, $8, NOW(), NOW())",
            &[&id, &top_unit_name, &unit_name, &cycle_year, &cycle_month, &description, &session.person_unique, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// POST /attendance/assemble/control/attendancestatisticrequirelog
pub async fn attendancestatisticrequirelog_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    require_admin(&pool, &session).await?;

    let require_type = json_str(&payload, "requireType");
    let status = payload
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("waiting")
        .to_string();

    if require_type.is_empty() {
        return Err(AppError::BadRequest("requireType is required".to_string()));
    }

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_attendance_statistic_require_log (id, require_type, status, creator_person, creator, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, NOW(), NOW())",
            &[&id, &require_type, &status, &session.person_unique, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("requireType".to_string(), Value::String(require_type)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// POST /attendance/assemble/control/attendanceworkdayconfig
pub async fn attendanceworkdayconfig_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    require_admin(&pool, &session).await?;

    let work_date = json_str(&payload, "workDate");
    let is_workday = payload
        .get("isWorkday")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    if work_date.is_empty() {
        return Err(AppError::BadRequest("workDate is required".to_string()));
    }

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_attendance_workday_config (id, work_date, is_workday, creator_person, creator, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, NOW(), NOW())",
            &[&id, &work_date, &is_workday, &session.person_unique, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("workDate".to_string(), Value::String(work_date)),
            ("isWorkday".to_string(), Value::Bool(is_workday)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// POST /attendance/assemble/control/workplace
pub async fn workplace_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    require_admin(&pool, &session).await?;

    let name = json_str(&payload, "name");
    let address = json_opt_str(&payload, "address");

    if name.is_empty() {
        return Err(AppError::BadRequest("name is required".to_string()));
    }

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_attendance_workplace (id, name, address, creator_person, creator, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, NOW(), NOW())",
            &[&id, &name, &address, &session.person_unique, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ── legacy DELETE（13 个，链式注册到既有路径；真实 DELETE + 权限校验） ──

/// DELETE /attendance/assemble/control/attendanceadmin/{id}
pub async fn attendanceadmin_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_admin_record(
        &pool,
        "x_attendance_admin",
        &id,
        &session,
        "attendance admin",
    )
    .await
}

/// DELETE /attendance/assemble/control/attendanceappealInfo/{id}
pub async fn attendanceappealInfo_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_owned_record(&pool, "x_attendance_appeal_info", &id, &session).await
}

/// DELETE /attendance/assemble/control/attendancedetail/{id}
pub async fn attendancedetail_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_owned_record(&pool, "x_attendance_detail", &id, &session).await
}

/// DELETE /attendance/assemble/control/attendancedetail/mobile/{id}
pub async fn attendancedetail_mobile_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_owned_record(&pool, "x_attendance_detail", &id, &session).await
}

/// DELETE /attendance/assemble/control/attendanceemployeeconfig/{id}
pub async fn attendanceemployeeconfig_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_admin_record(
        &pool,
        "x_attendance_employee_config",
        &id,
        &session,
        "employee config",
    )
    .await
}

/// DELETE /attendance/assemble/control/attendanceimportfileinfo/{id}
pub async fn attendanceimportfileinfo_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_admin_record(
        &pool,
        "x_attendance_import_file_info",
        &id,
        &session,
        "import file info",
    )
    .await
}

/// DELETE /attendance/assemble/control/attendanceschedulesetting/{id}
pub async fn attendanceschedulesetting_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_admin_record(
        &pool,
        "x_attendance_schedule_setting",
        &id,
        &session,
        "schedule setting",
    )
    .await
}

/// DELETE /attendance/assemble/control/attendanceselfholiday/{id}
pub async fn attendanceselfholiday_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_owned_record(&pool, "x_attendance_selfholiday", &id, &session).await
}

/// DELETE /attendance/assemble/control/attendancesetting/{id}
pub async fn attendancesetting_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_admin_record(
        &pool,
        "x_attendance_setting",
        &id,
        &session,
        "attendance setting",
    )
    .await
}

/// DELETE /attendance/assemble/control/attendancestatisticalcycle/{id}
pub async fn attendancestatisticalcycle_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_admin_record(
        &pool,
        "x_attendance_statistical_cycle",
        &id,
        &session,
        "statistical cycle",
    )
    .await
}

/// DELETE /attendance/assemble/control/attendancestatisticrequirelog/{id}
pub async fn attendancestatisticrequirelog_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_admin_record(
        &pool,
        "x_attendance_statistic_require_log",
        &id,
        &session,
        "statistic require log",
    )
    .await
}

/// DELETE /attendance/assemble/control/attendanceworkdayconfig/{id}
pub async fn attendanceworkdayconfig_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_admin_record(
        &pool,
        "x_attendance_workday_config",
        &id,
        &session,
        "workday config",
    )
    .await
}

/// DELETE /attendance/assemble/control/workplace/{id}
pub async fn workplace_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_admin_record(&pool, "x_attendance_workplace", &id, &session, "workplace").await
}

/// DELETE /attendance/assemble/control/selfholidaysimple/docId/{docId}
pub async fn selfholidaysimple_docId_docId_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(doc_id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_owned_record(&pool, "x_attendance_selfholiday", &doc_id, &session).await
}

// ── v2 group（6 个） ────────────────────────────────────────────────

/// GET /attendance/assemble/control/v2/group/{id}
pub async fn v2_group_get(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, group_name, check_type, top_unit, unit_list, shift_id, status, assist_admin_list, participate_list, work_place_id_list, work_date_list, start_date, end_date, operator, creator_person, create_time, update_time \
             FROM x_attendance_v2_group WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "groupName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("group_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "checkType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("check_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "unitList".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("unit_list")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "shiftId".to_string(),
                    Value::String(row.get::<_, Option<String>>("shift_id").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i32>>("status").unwrap_or(0),
                    )),
                ),
                (
                    "participateList".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("participate_list")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "startDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("start_date")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "endDate".to_string(),
                    Value::String(row.get::<_, Option<String>>("end_date").unwrap_or_default()),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("attendance group not found"))),
    }
}

/// GET /attendance/assemble/control/v2/group/{id}/delete
pub async fn v2_group_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_owned_record(&pool, "x_attendance_v2_group", &id, &session).await
}

/// GET /attendance/assemble/control/v2/group/{id}/refresh/participate
pub async fn v2_group_refresh_participate(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let Some(sess) = session.as_deref() else {
        return Err(AppError::Unauthorized);
    };
    // 考勤组是配置人自己的行（同组 delete 走 creator_person 归属档），刷新成员名单按归属收；
    // 下面调的归属基座内含管理员放行支路，所以管理员仍能刷他人的组。
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT creator_person FROM x_attendance_v2_group WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Ok(Json(ActionResult::error("attendance group not found")));
    };
    let owner: String = row
        .get::<_, Option<String>>("creator_person")
        .unwrap_or_default();
    shared::middleware::require_owner(&pool, sess, &owner).await?;

    let n = client
        .execute(
            "UPDATE x_attendance_v2_group SET update_time = NOW() WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if n == 0 {
        return Ok(Json(ActionResult::error("attendance group not found")));
    }

    // ── 真实重算参与人名单 ────────────────────────────────────────────
    // 旧实现只 UPDATE update_time 就回 participateRefreshed=true，名单一字未变，
    // H5 打卡永远命中不到考勤组。现在：unit_list（参与单位）→ x_org_person 名册
    // （unit_id 命中且未删）→ 取其 person（登录账号）列，只保留 auth_person 里
    // unique_id 命中且未删的账号；与既有名单中仍有效的账号并集去重后写回。
    let cfg = client
        .query_opt(
            "SELECT unit_list, participate_list FROM x_attendance_v2_group WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let (unit_list, current_list) = match cfg {
        Some(row) => (
            row.get::<_, Option<String>>("unit_list")
                .unwrap_or_default(),
            row.get::<_, Option<String>>("participate_list")
                .unwrap_or_default(),
        ),
        None => (String::new(), String::new()),
    };
    let split_ids = |raw: &str| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for part in raw.split(',') {
            let p = part.trim();
            if !p.is_empty() && !out.iter().any(|x| x == p) {
                out.push(p.to_string());
            }
        }
        out
    };
    let unit_ids = split_ids(&unit_list);
    let existing = split_ids(&current_list);

    let mut matched: Vec<String> = Vec::new();
    let mut unresolved: Vec<String> = Vec::new();
    if !unit_ids.is_empty() {
        let roster = client
            .query(
                "SELECT id, person FROM x_org_person WHERE unit_id = ANY($1) AND deleted_at IS NULL",
                &[&unit_ids],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        let mut candidates: Vec<String> = Vec::new();
        for row in roster.iter() {
            match row.get::<_, Option<String>>("person") {
                Some(p) if !p.trim().is_empty() => {
                    let p = p.trim().to_string();
                    if !candidates.contains(&p) {
                        candidates.push(p);
                    }
                }
                // person 为空的名册行映射不出登录账号：记名册 id 便于定位
                _ => unresolved.push(row.get::<_, String>("id")),
            }
        }
        if !candidates.is_empty() {
            let valid_rows = client
                .query(
                    "SELECT unique_id FROM auth_person WHERE unique_id = ANY($1) AND deleted_at IS NULL",
                    &[&candidates],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            let valid: Vec<String> = valid_rows
                .iter()
                .map(|r| r.get::<_, String>("unique_id"))
                .collect();
            for cand in candidates {
                if valid.contains(&cand) {
                    matched.push(cand);
                } else {
                    unresolved.push(cand);
                }
            }
        }
    }

    // 既有名单里仍能解析到 auth_person 的账号保留，新映射到的账号并集去重
    let mut merged: Vec<String> = Vec::new();
    if !existing.is_empty() {
        let rows = client
            .query(
                "SELECT unique_id FROM auth_person WHERE unique_id = ANY($1) AND deleted_at IS NULL",
                &[&existing],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        let valid: Vec<String> = rows
            .iter()
            .map(|r| r.get::<_, String>("unique_id"))
            .collect();
        for e in existing {
            if valid.contains(&e) && !merged.contains(&e) {
                merged.push(e);
            }
        }
    }
    let mut written = 0i64;
    for m in &matched {
        if !merged.contains(m) {
            merged.push(m.clone());
            written += 1;
        }
    }
    if written > 0 {
        let merged_join = merged.join(",");
        client
            .execute(
                "UPDATE x_attendance_v2_group SET participate_list = $2, update_time = NOW() WHERE id = $1",
                &[&id, &merged_join],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }

    let reason = if written > 0 {
        String::new()
    } else if unit_ids.is_empty() {
        "考勤组未配置参与单位，无可展开成员".to_string()
    } else if matched.is_empty() {
        "参与单位下的人员未关联登录账号".to_string()
    } else {
        "参与单位下可映射的登录账号均已在名单中".to_string()
    };
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("refreshed".to_string(), Value::Bool(written > 0)),
            (
                "matched".to_string(),
                Value::Number(serde_json::Number::from(matched.len())),
            ),
            (
                "written".to_string(),
                Value::Number(serde_json::Number::from(written)),
            ),
            (
                "unresolved".to_string(),
                Value::Array(unresolved.iter().cloned().map(Value::String).collect()),
            ),
            ("reason".to_string(), Value::String(reason)),
        ]),
    ))))
}

/// GET /attendance/assemble/control/v2/group/person/{person}/date/{date}
pub async fn v2_group_person_date(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((_person, date)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    // 考勤组成员名单属隐私：以会话登录人为属主事实源，忽略路径 {person}。原先无
    // 会话、直接按路径 {person} 过滤 participate_list，前端 AttendanceApp.vue 把
    // session.user.unique 塞进 {person}=假过滤——攻击者替换他人 unique 即可枚举其
    // 所属考勤组及同组成员 participate_list（IDOR + 名单泄漏）。
    let person = session.person_unique.clone();
    let rows = client
        .query(
            "SELECT id, group_name, check_type, shift_id, participate_list, start_date, end_date \
             FROM x_attendance_v2_group \
             WHERE (',' || COALESCE(participate_list, '') || ',') LIKE ('%,' || $1 || ',%') \
               AND (start_date IS NULL OR start_date = '' OR start_date <= $2) \
               AND (end_date IS NULL OR end_date = '' OR end_date >= $2) \
             ORDER BY create_time DESC",
            &[&person, &date],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "groupName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("group_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "checkType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("check_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "shiftId".to_string(),
                    Value::String(row.get::<_, Option<String>>("shift_id").unwrap_or_default()),
                ),
                (
                    "participateList".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("participate_list")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// POST /attendance/assemble/control/v2/group
pub async fn v2_group_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    require_admin(&pool, &session).await?;

    let group_name = json_str(&payload, "groupName");
    if group_name.is_empty() {
        return Err(AppError::BadRequest("groupName is required".to_string()));
    }

    let check_type = json_str(&payload, "checkType");
    let top_unit = json_opt_str(&payload, "topUnit");
    let unit_list = json_join(&payload, "unitList");
    let shift_id = json_opt_str(&payload, "shiftId");
    let participate_list = json_join(&payload, "participateList");
    let assist_admin_list = json_join(&payload, "assistAdminList");
    let work_place_id_list = json_join(&payload, "workPlaceIdList");
    let work_date_list = json_str(&payload, "workDateList");
    let start_date = json_opt_str(&payload, "startDate");
    let end_date = json_opt_str(&payload, "endDate");
    let status = payload.get("status").and_then(|v| v.as_i64()).unwrap_or(1) as i32;

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_attendance_v2_group (id, group_name, check_type, top_unit, unit_list, shift_id, status, assist_admin_list, participate_list, work_place_id_list, work_date_list, start_date, end_date, operator, creator_person, create_time, update_time) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,NOW(),NOW())",
            &[&id, &group_name, &check_type, &top_unit, &unit_list, &shift_id, &status, &assist_admin_list, &participate_list, &work_place_id_list, &work_date_list, &start_date, &end_date, &session.person_unique, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("groupName".to_string(), Value::String(group_name)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// PUT /attendance/assemble/control/v2/group
///
/// 考勤组编辑：只写请求体里显式给出的键，未给出的列保持原值。
/// 鉴权同 v2_group_create（require_admin）；会话提取用 Option 只为让无会话回 401
/// 而不是 axum 缺扩展时的 500（路由层在全局认证中间件之后，生产中不会缺会话）。
pub async fn v2_group_update(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let Some(sess) = session.as_deref() else {
        return Err(AppError::Unauthorized);
    };
    require_admin(&pool, sess).await?;

    let id = json_str(&payload, "id").trim().to_string();
    if id.is_empty() {
        return Err(AppError::BadRequest("id is required".to_string()));
    }
    let group_name = if payload.get("groupName").is_some() {
        let trimmed = json_str(&payload, "groupName").trim().to_string();
        if trimmed.is_empty() {
            return Err(AppError::BadRequest("groupName is required".to_string()));
        }
        Some(trimmed)
    } else {
        None
    };
    let check_type = payload
        .get("checkType")
        .map(|_| json_str(&payload, "checkType"));
    let top_unit = json_opt_str(&payload, "topUnit");
    let unit_list = payload
        .get("unitList")
        .map(|_| json_join(&payload, "unitList"));
    let shift_id = json_opt_str(&payload, "shiftId");
    let participate_list = payload
        .get("participateList")
        .map(|_| json_join(&payload, "participateList"));
    let assist_admin_list = payload
        .get("assistAdminList")
        .map(|_| json_join(&payload, "assistAdminList"));
    let work_place_id_list = payload
        .get("workPlaceIdList")
        .map(|_| json_join(&payload, "workPlaceIdList"));
    let work_date_list = payload
        .get("workDateList")
        .map(|_| json_str(&payload, "workDateList"));
    let start_date = json_opt_str(&payload, "startDate");
    let end_date = json_opt_str(&payload, "endDate");
    let status = payload
        .get("status")
        .and_then(|v| v.as_i64())
        .map(|v| v as i32);

    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "UPDATE x_attendance_v2_group SET \
               group_name = COALESCE($2, group_name), \
               check_type = COALESCE($3, check_type), \
               top_unit = COALESCE($4, top_unit), \
               unit_list = COALESCE($5, unit_list), \
               shift_id = COALESCE($6, shift_id), \
               participate_list = COALESCE($7, participate_list), \
               assist_admin_list = COALESCE($8, assist_admin_list), \
               work_place_id_list = COALESCE($9, work_place_id_list), \
               work_date_list = COALESCE($10, work_date_list), \
               start_date = COALESCE($11, start_date), \
               end_date = COALESCE($12, end_date), \
               status = COALESCE($13, status), \
               update_time = NOW() \
             WHERE id = $1",
            &[
                &id,
                &group_name,
                &check_type,
                &top_unit,
                &unit_list,
                &shift_id,
                &participate_list,
                &assist_admin_list,
                &work_place_id_list,
                &work_date_list,
                &start_date,
                &end_date,
                &status,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Err(AppError::NotFound);
    }

    // 回读复用 v2_group_get，保证返回与读端同形（9 键）。
    v2_group_get(pool, Path(id)).await
}

/// POST /attendance/assemble/control/v2/group/list/{page}/size/{size}
pub async fn v2_group_list_page_size(
    pool: Extension<Pool>,
    Path((page, size)): Path<(i64, i64)>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let (limit, offset) = json_page(page, size)?;
    let client = shared::db::acquire(&pool).await?;

    let filter_name = body
        .as_ref()
        .map(|Json(b)| {
            b.get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        })
        .unwrap_or_default();
    let filter_name = shared::db::escape_like(&filter_name);

    let d = dialect();
    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_attendance_v2_group WHERE ($1 = '' OR group_name ILIKE ('%' || $1 || '%'))",
            &[&filter_name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    let sql = format!(
        "SELECT id, group_name, check_type, unit_list, shift_id, status, participate_list, start_date, end_date, create_time \
         FROM x_attendance_v2_group WHERE ($1 = '' OR group_name ILIKE ('%' || $1 || '%')) \
         ORDER BY create_time DESC LIMIT {} OFFSET {}",
        d.cast_bigint_param(2),
        d.cast_bigint_param(3),
    );
    let rows = client
        .query(&sql, &[&filter_name, &limit, &offset])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "groupName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("group_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "checkType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("check_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "unitList".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("unit_list")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "shiftId".to_string(),
                    Value::String(row.get::<_, Option<String>>("shift_id").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i32>>("status").unwrap_or(0),
                    )),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        0,
    )))
}

// ── v2 shift（5 个） ───────────────────────────────────────────────

/// GET /attendance/assemble/control/v2/shift/{id}
pub async fn v2_shift_get(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, shift_name, on_duty_time, off_duty_time, work_time, serial_no, properties_json, operator, create_time, update_time \
             FROM x_attendance_v2_shift WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "shiftName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("shift_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "onDutyTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("on_duty_time")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "offDutyTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("off_duty_time")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "workTime".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i32>>("work_time").unwrap_or(0),
                    )),
                ),
                (
                    "serialNo".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("serial_no").unwrap_or(0),
                    )),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => Ok(Json(ActionResult::error("shift not found"))),
    }
}

/// GET /attendance/assemble/control/v2/shift/delete/{id}
pub async fn v2_shift_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_owned_record(&pool, "x_attendance_v2_shift", &id, &session).await
}

/// POST /attendance/assemble/control/v2/shift/create
pub async fn v2_shift_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let mut client = shared::db::acquire(&pool).await?;
    require_admin(&pool, &session).await?;
    let tx = client.transaction().await?;
    // MAX(serial_no)+1 是读-改-写序号分配；全表级串行化避免并发创建拿到相同序号
    tx.execute("SELECT pg_advisory_xact_lock($1)", &[&7483915620144i64])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let shift_name = json_str(&payload, "shiftName");
    if shift_name.is_empty() {
        return Err(AppError::BadRequest("shiftName is required".to_string()));
    }

    let on_duty_time = json_str(&payload, "onDutyTime");
    let off_duty_time = json_str(&payload, "offDutyTime");
    let work_time = payload
        .get("workTime")
        .and_then(|v| v.as_i64())
        .unwrap_or(0) as i32;
    let properties_json = match payload.get("properties") {
        Some(v) => v.to_string(),
        None => "{}".to_string(),
    };
    let serial_no: i64 = tx
        .query_one(
            "SELECT COALESCE(MAX(serial_no), 0) + 1 AS next FROM x_attendance_v2_shift",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    let id = uuid::Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO x_attendance_v2_shift (id, shift_name, on_duty_time, off_duty_time, work_time, serial_no, properties_json, operator, creator_person, create_time, update_time) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,NOW(),NOW())",
        &[&id, &shift_name, &on_duty_time, &off_duty_time, &work_time, &serial_no, &properties_json, &session.person_unique, &session.person_unique],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("shiftName".to_string(), Value::String(shift_name)),
            (
                "serialNo".to_string(),
                Value::Number(serde_json::Number::from(serial_no)),
            ),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// POST /attendance/assemble/control/v2/shift/list/{page}/size/{size}
pub async fn v2_shift_list_page_size(
    pool: Extension<Pool>,
    Path((page, size)): Path<(i64, i64)>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let (limit, offset) = json_page(page, size)?;
    let client = shared::db::acquire(&pool).await?;

    // 与 v2_group_list 同款可选 name 过滤（班次名称模糊检索）。此前缺位：
    // 前端传 {name} 被静默忽略，班次检索永不生效。
    let filter_name = body
        .as_ref()
        .map(|Json(b)| {
            b.get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        })
        .unwrap_or_default();
    let filter_name = shared::db::escape_like(&filter_name);

    let d = dialect();
    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_attendance_v2_shift WHERE ($1 = '' OR shift_name ILIKE ('%' || $1 || '%'))",
            &[&filter_name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    let sql = format!(
        "SELECT id, shift_name, on_duty_time, off_duty_time, work_time, serial_no \
         FROM x_attendance_v2_shift WHERE ($1 = '' OR shift_name ILIKE ('%' || $1 || '%')) ORDER BY serial_no ASC LIMIT {} OFFSET {}",
        d.cast_bigint_param(2),
        d.cast_bigint_param(3),
    );
    let rows = client
        .query(&sql, &[&filter_name, &limit, &offset])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "shiftName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("shift_name")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "onDutyTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("on_duty_time")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "offDutyTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("off_duty_time")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "workTime".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i32>>("work_time").unwrap_or(0),
                    )),
                ),
                (
                    "serialNo".to_string(),
                    Value::Number(serde_json::Number::from(
                        row.get::<_, Option<i64>>("serial_no").unwrap_or(0),
                    )),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        0,
    )))
}

/// POST /attendance/assemble/control/v2/shift/update
pub async fn v2_shift_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let id = json_str(&payload, "id");
    if id.is_empty() {
        return Err(AppError::BadRequest("id is required".to_string()));
    }

    let row = client
        .query_opt(
            "SELECT shift_name, on_duty_time, off_duty_time, work_time, creator_person FROM x_attendance_v2_shift WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let Some(row) = row else {
        return Ok(Json(ActionResult::error("shift not found")));
    };

    let owner: String = row
        .get::<_, Option<String>>("creator_person")
        .unwrap_or_default();
    shared::middleware::require_owner(&pool, &session, &owner).await?;

    let shift_name = payload
        .get("shiftName")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            row.get::<_, Option<String>>("shift_name")
                .unwrap_or_default()
        });
    let on_duty_time = payload
        .get("onDutyTime")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            row.get::<_, Option<String>>("on_duty_time")
                .unwrap_or_default()
        });
    let off_duty_time = payload
        .get("offDutyTime")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            row.get::<_, Option<String>>("off_duty_time")
                .unwrap_or_default()
        });
    let work_time = payload
        .get("workTime")
        .and_then(|v| v.as_i64())
        .map(|v| v as i32)
        .unwrap_or_else(|| row.get::<_, Option<i32>>("work_time").unwrap_or(0));

    client
        .execute(
            "UPDATE x_attendance_v2_shift SET shift_name = $2, on_duty_time = $3, off_duty_time = $4, work_time = $5, update_time = NOW() WHERE id = $1",
            &[&id, &shift_name, &on_duty_time, &off_duty_time, &work_time],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("shiftName".to_string(), Value::String(shift_name)),
            ("updated".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ── v2 leave（5 个） ───────────────────────────────────────────────

/// GET /attendance/assemble/control/v2/leave/delete/{id}
pub async fn v2_leave_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_owned_record(&pool, "x_attendance_v2_leave", &id, &session).await
}

/// GET /attendance/assemble/control/v2/leave/import/result/flag/{flag}
pub async fn v2_leave_import_result_flag(
    pool: Extension<Pool>,
    Path(flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_attendance_v2_leave WHERE batch_flag = $1",
            &[&flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("flag".to_string(), Value::String(flag)),
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
        ]),
    ))))
}

/// POST /attendance/assemble/control/v2/leave
pub async fn v2_leave_create(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let mut person = json_str(&payload, "person");
    if person.is_empty() {
        person = session.person_unique.clone();
    }
    // 非本人请假需 admin（IDOR）
    if person != session.person_unique {
        require_admin(&pool, &session).await?;
    }

    let leave_type = json_str(&payload, "leaveType");
    if leave_type.is_empty() {
        return Err(AppError::BadRequest("leaveType is required".to_string()));
    }

    let start_time = json_str(&payload, "startTime");
    let end_time = json_str(&payload, "endTime");
    let description = json_opt_str(&payload, "description");
    let job_id = json_opt_str(&payload, "jobId");

    let id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_attendance_v2_leave (id, person, leave_type, start_time, end_time, description, job_id, batch_flag, creator_person, create_time, update_time) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,NULL,$8,NOW(),NOW())",
            &[&id, &person, &leave_type, &start_time, &end_time, &description, &job_id, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("person".to_string(), Value::String(person)),
            ("leaveType".to_string(), Value::String(leave_type)),
            ("created".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// POST /attendance/assemble/control/v2/leave/list/{page}/size/{size}
pub async fn v2_leave_list_page_size(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((page, size)): Path<(i64, i64)>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let (limit, offset) = json_page(page, size)?;
    let client = shared::db::acquire(&pool).await?;

    // 非 admin 只能查看本人请假记录（IDOR 读过滤）
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let filter_person = if admin {
        body.as_ref()
            .map(|Json(b)| {
                b.get("person")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string()
            })
            .unwrap_or_default()
    } else {
        session.person_unique.clone()
    };

    let d = dialect();
    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_attendance_v2_leave WHERE ($1 = '' OR person = $1)",
            &[&filter_person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    let sql = format!(
        "SELECT id, person, leave_type, start_time, end_time, batch_flag, creator_person, create_time \
         FROM x_attendance_v2_leave WHERE ($1 = '' OR person = $1) \
         ORDER BY create_time DESC LIMIT {} OFFSET {}",
        d.cast_bigint_param(2),
        d.cast_bigint_param(3),
    );
    let rows = client
        .query(&sql, &[&filter_person, &limit, &offset])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "person".to_string(),
                    Value::String(row.get::<_, Option<String>>("person").unwrap_or_default()),
                ),
                (
                    "leaveType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("leave_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "startTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("start_time")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "endTime".to_string(),
                    Value::String(row.get::<_, Option<String>>("end_time").unwrap_or_default()),
                ),
                (
                    "batchFlag".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("batch_flag")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        0,
    )))
}

/// POST /attendance/assemble/control/v2/leave/import
pub async fn v2_leave_import(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let flag = payload
        .get("flag")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

    let rows = payload
        .get("rows")
        .and_then(|v| v.as_array())
        .ok_or_else(|| AppError::BadRequest("rows array is required".to_string()))?;

    if rows.is_empty() {
        return Err(AppError::BadRequest("rows must not be empty".to_string()));
    }

    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let mut inserted: i64 = 0;

    for item in rows {
        let mut person = item
            .get("person")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if person.is_empty() {
            person = session.person_unique.clone();
        }
        if !admin && person != session.person_unique {
            return Err(AppError::Forbidden);
        }
        let leave_type = item
            .get("leaveType")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if leave_type.is_empty() {
            return Err(AppError::BadRequest(
                "each row requires leaveType".to_string(),
            ));
        }
        let start_time = item
            .get("startTime")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let end_time = item
            .get("endTime")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let description = item
            .get("description")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let job_id: Option<String> = None;
        let id = uuid::Uuid::new_v4().to_string();

        let n = client
            .execute(
                "INSERT INTO x_attendance_v2_leave (id, person, leave_type, start_time, end_time, description, job_id, batch_flag, creator_person, create_time, update_time) \
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,NOW(),NOW())",
                &[&id, &person, &leave_type, &start_time, &end_time, &description, &job_id, &flag, &session.person_unique],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        inserted += n as i64;
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("flag".to_string(), Value::String(flag)),
            (
                "inserted".to_string(),
                Value::Number(serde_json::Number::from(inserted)),
            ),
        ]),
    ))))
}

// ── v2 config（4 个，复用 x_attendance_config 分类存储） ────────────

/// GET /attendance/assemble/control/v2/config
pub async fn v2_config_get(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, value, creator, create_time FROM x_attendance_config WHERE category = 'v2' ORDER BY name",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let mut result = serde_json::Map::new();
    for row in &rows {
        let name: String = row.get::<_, Option<String>>("name").unwrap_or_default();
        let value: Option<String> = row.get("value");
        result.insert(name, Value::String(value.unwrap_or_default()));
    }

    Ok(Json(ActionResult::success(Value::Object(result))))
}

/// POST /attendance/assemble/control/v2/config
pub async fn v2_config_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    require_admin(&pool, &session).await?;

    let name = json_str(&payload, "name");
    let value = json_opt_str(&payload, "value");

    if name.is_empty() {
        return Err(AppError::BadRequest("name is required".to_string()));
    }

    let existing = client
        .query_opt(
            "SELECT id FROM x_attendance_config WHERE category = 'v2' AND name = $1",
            &[&name],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let id = match existing {
        Some(row) => {
            let id: String = row.get::<_, Option<String>>("id").unwrap_or_default();
            client
                .execute(
                    "UPDATE x_attendance_config SET value = $2, update_time = NOW() WHERE id = $1",
                    &[&id, &value],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            id
        }
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            client
                .execute(
                    "INSERT INTO x_attendance_config (id, name, value, category, creator, creator_person, create_time, update_time) \
                     VALUES ($1, $2, $3, 'v2', $4, $5, NOW(), NOW())",
                    &[&id, &name, &value, &session.person_unique, &session.person_unique],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            id
        }
    };

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            ("saved".to_string(), Value::Bool(true)),
        ]),
    ))))
}

/// GET /attendance/assemble/control/v2/config/person
pub async fn v2_config_person_get(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, value, create_time FROM x_attendance_config WHERE category = 'v2_person' AND creator = $1 ORDER BY name",
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let mut result = serde_json::Map::new();
    for row in &rows {
        let name: String = row.get::<_, Option<String>>("name").unwrap_or_default();
        let value: Option<String> = row.get("value");
        result.insert(name, Value::String(value.unwrap_or_default()));
    }

    Ok(Json(ActionResult::success(Value::Object(result))))
}

/// POST /attendance/assemble/control/v2/config/person
pub async fn v2_config_person_post(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let name = json_str(&payload, "name");
    let value = json_opt_str(&payload, "value");

    if name.is_empty() {
        return Err(AppError::BadRequest("name is required".to_string()));
    }

    let existing = client
        .query_opt(
            "SELECT id FROM x_attendance_config WHERE category = 'v2_person' AND name = $1 AND creator = $2",
            &[&name, &sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let id = match existing {
        Some(row) => {
            let id: String = row.get::<_, Option<String>>("id").unwrap_or_default();
            client
                .execute(
                    "UPDATE x_attendance_config SET value = $2, update_time = NOW() WHERE id = $1",
                    &[&id, &value],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            id
        }
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            client
                .execute(
                    "INSERT INTO x_attendance_config (id, name, value, category, creator, creator_person, create_time, update_time) \
                     VALUES ($1, $2, $3, 'v2_person', $4, $5, NOW(), NOW())",
                    &[&id, &name, &value, &sess.person_unique, &sess.person_unique],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            id
        }
    };

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("name".to_string(), Value::String(name)),
            ("saved".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ── v2 record / detail / my（4 个） ────────────────────────────────

/// GET /attendance/assemble/control/v2/record/{id}
pub async fn v2_record_get(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, user_id, check_in_time, check_out_time, status, create_time FROM x_attendance_record WHERE id = $1 AND {}",
                owner_scope(&["user_id"], "$2")
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let result = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("userId".to_string(), Value::String(row.get("user_id"))),
                (
                    "checkInTime".to_string(),
                    Value::String(row.get("check_in_time")),
                ),
                (
                    "checkOutTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("check_out_time")
                            .unwrap_or_default(),
                    ),
                ),
                ("status".to_string(), Value::String(row.get("status"))),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(result)))
        }
        None => {
            if owned_read_row_exists(&client, "x_attendance_record", &id).await? {
                return Err(AppError::Forbidden);
            }
            Ok(Json(ActionResult::error("record not found")))
        }
    }
}

/// POST /attendance/assemble/control/v2/record/list/{page}/size/{size}
pub async fn v2_record_list_page_size(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((page, size)): Path<(i64, i64)>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：会话门 + 人员收窄。admin（scope=None）保留 body.userId 过滤能力（空=全部），
    // 其他人强制只看本人（requested 的 userId 只用于说明，不参与 SQL）。
    let session = require_session(session)?;
    let scope = detail_person_scope(&pool, &session).await;
    let (limit, offset) = json_page(page, size)?;
    let client = shared::db::acquire(&pool).await?;

    let requested_user = body
        .as_ref()
        .map(|Json(b)| {
            b.get("userId")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        })
        .unwrap_or_default();
    let filter_user = match scope {
        Some(me) => me,
        None => requested_user,
    };

    let d = dialect();
    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_attendance_record WHERE ($1 = '' OR user_id = $1)",
            &[&filter_user],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    let sql = format!(
        "SELECT id, user_id, check_in_time, check_out_time, status, create_time \
         FROM x_attendance_record WHERE ($1 = '' OR user_id = $1) \
         ORDER BY create_time DESC LIMIT {} OFFSET {}",
        d.cast_bigint_param(2),
        d.cast_bigint_param(3),
    );
    let rows = client
        .query(&sql, &[&filter_user, &limit, &offset])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("userId".to_string(), Value::String(row.get("user_id"))),
                (
                    "checkInTime".to_string(),
                    Value::String(row.get("check_in_time")),
                ),
                (
                    "checkOutTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("check_out_time")
                            .unwrap_or_default(),
                    ),
                ),
                ("status".to_string(), Value::String(row.get("status"))),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        0,
    )))
}

/// POST /attendance/assemble/control/v2/detail/list/{page}/size/{size}
pub async fn v2_detail_list_page_size(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((page, size)): Path<(i64, i64)>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let (limit, offset) = json_page(page, size)?;
    let client = shared::db::acquire(&pool).await?;

    let empty = String::new();
    // 非 admin 只能查看本人考勤明细（IDOR 读过滤）
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let filter_person = if admin {
        body.as_ref()
            .map(|Json(b)| {
                b.get("personId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string()
            })
            .unwrap_or_default()
    } else {
        session.person_unique.clone()
    };
    let filter_status = body
        .as_ref()
        .map(|Json(b)| {
            b.get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        })
        .unwrap_or(empty);

    let d = dialect();
    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_attendance_detail WHERE ($1 = '' OR person_id = $1) AND ($2 = '' OR status = $2)",
            &[&filter_person, &filter_status],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    let sql = format!(
        "SELECT id, person_id, date, status, unit_id, file_id, create_time \
         FROM x_attendance_detail WHERE ($1 = '' OR person_id = $1) AND ($2 = '' OR status = $2) \
         ORDER BY create_time DESC LIMIT {} OFFSET {}",
        d.cast_bigint_param(3),
        d.cast_bigint_param(4),
    );
    let rows = client
        .query(&sql, &[&filter_person, &filter_status, &limit, &offset])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "date".to_string(),
                    Value::String(row.get::<_, Option<String>>("date").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
                (
                    "fileId".to_string(),
                    Value::String(row.get::<_, Option<String>>("file_id").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        total,
        0,
    )))
}

/// POST /attendance/assemble/control/v2/my/statistic
pub async fn v2_my_statistic(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    // 统计月份：body 可传 year/month，缺省取当前月
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let default_month = crate::month_prefix_from_unix(now);
    let month = body
        .as_ref()
        .map(|Json(b)| {
            let year = b.get("year").and_then(|v| v.as_str()).unwrap_or("");
            let month = b.get("month").and_then(|v| v.as_str()).unwrap_or("");
            if year.is_empty() || month.is_empty() {
                String::new()
            } else {
                format!("{}-{}", year, month)
            }
        })
        .filter(|s| !s.is_empty())
        .unwrap_or(default_month);

    let pattern = format!("{}%", month);
    let rows = client
        .query(
            "SELECT status, COUNT(*) AS cnt FROM x_attendance_detail WHERE person_id = $1 AND date LIKE $2 GROUP BY status ORDER BY status LIMIT 100",
            &[&session.person_unique, &pattern],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let by_status: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
                (
                    "count".to_string(),
                    Value::Number(serde_json::Number::from(row.get::<_, i64>("cnt"))),
                ),
            ]))
        })
        .collect();

    let record_count: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_attendance_record WHERE user_id = $1 AND create_time LIKE $2",
            &[&session.person_unique, &pattern],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "person".to_string(),
                Value::String(session.person_unique.clone()),
            ),
            ("month".to_string(), Value::String(month)),
            ("detailByStatus".to_string(), Value::Array(by_status)),
            (
                "recordCount".to_string(),
                Value::Number(serde_json::Number::from(record_count)),
            ),
        ]),
    ))))
}

/// 由 Unix 秒计算 "YYYY-MM" 前缀（my/statistic 缺省月份用，避免引 chrono）。
pub(crate) fn month_prefix_from_unix(secs: u64) -> String {
    // days since epoch → civil date (Howard Hinnant algorithm)
    let days = secs / 86_400;
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}", year, m)
}

/// 由 Unix 秒计算 "YYYY-MM-DD"（v2 mobile/record 缺省日期用，同一历法算法）。
pub(crate) fn date_string_from_unix(secs: u64) -> String {
    let days = secs / 86_400;
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let d = doy - (153 * mp + 2) / 5 + 1;
    let year = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02}", year, m, d)
}

// ════════════════════════════════════════════════════════════════════
// plan002 U2 — legacy 族闭合（dingding/qywx + v2 剩余端点，共 49 个）
//
// 对齐 docs/solutions/security-issues/idor-vulnerability-write-handlers.md：
//   - 管理资源（dingding/qywx 数据清理、统计重算、v2 workplace、排班配置、
//     appeal 管理员操作）一律 require_admin 门禁；
//   - 个人资源（appeal 流转、record 删除、mobile 打卡）require_owner 或
//     会话强制本人；
// 归一化查重：groupschedule 按 (group,user,date) 幂等去重；workplace 按
// name 归一化（trim+lower）查重；mobile check 同人同日同类型拒绝重复打卡。
// ════════════════════════════════════════════════════════════════════

pub(crate) fn normalize_key(s: &str) -> String {
    s.trim().to_lowercase()
}

// ── dingding / qywx 族（16 个端点共享的私有实现） ───────────────────

async fn ddqy_delete_all(
    pool: &Pool,
    detail_table: &str,
    sync_type: &str,
    session: &shared::session::Session,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(pool, session).await?;
    let client = shared::db::acquire(pool).await?;

    let n_detail = client
        .execute(&format!("DELETE FROM {} WHERE 1 = 1", detail_table), &[])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let n_sync = client
        .execute(
            "DELETE FROM x_attendance_sync_record WHERE type = $1",
            &[&sync_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "detailDeleted".to_string(),
                Value::Number(serde_json::Number::from(n_detail as i64)),
            ),
            (
                "syncRecordDeleted".to_string(),
                Value::Number(serde_json::Number::from(n_sync as i64)),
            ),
        ]),
    ))))
}

async fn ddqy_sync_start(
    pool: &Pool,
    sync_type: &str,
    from: &str,
    to: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if from.trim().is_empty() || to.trim().is_empty() {
        return Err(AppError::BadRequest(
            "dateFrom/dateTo is required".to_string(),
        ));
    }
    let client = shared::db::acquire(pool).await?;

    let id = uuid::Uuid::new_v4().to_string();
    let status = "成功";
    client
        .execute(
            "INSERT INTO x_attendance_sync_record (id, type, status, exception_message, start_date, end_date, create_time, update_time) \
             VALUES ($1, $2, $3, NULL, $4, $5, NOW(), NOW())",
            &[&id, &sync_type, &status, &from, &to],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("value".to_string(), Value::Bool(true)),
            ("syncId".to_string(), Value::String(id)),
        ]),
    ))))
}

async fn ddqy_sync_list(
    pool: &Pool,
    sync_type: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;

    let rows = client
        .query(
            "SELECT id, type, status, exception_message, start_date, end_date, create_time \
             FROM x_attendance_sync_record WHERE type = $1 ORDER BY create_time DESC",
            &[&sync_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "type".to_string(),
                    Value::String(row.get::<_, Option<String>>("type").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
                (
                    "exceptionMessage".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("exception_message")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "startDate".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("start_date")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "endDate".to_string(),
                    Value::String(row.get::<_, Option<String>>("end_date").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

async fn ddqy_attendance_list_next(
    pool: &Pool,
    detail_table: &str,
    id: &str,
    count: i64,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if !(1..=500).contains(&count) {
        return Err(AppError::BadRequest("count must be in 1..=500".to_string()));
    }
    let client = shared::db::acquire(pool).await?;

    let filter_user = body
        .as_ref()
        .map(|Json(b)| {
            b.get("user")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string()
        })
        .unwrap_or_default();

    // id 为空串表示从头开始（ActionListDDAttendanceDetail 语义）
    let sql = format!(
        "SELECT id, user_id, time, checkin_type, location_result, source_type \
         FROM {tbl} \
         WHERE ($1 = '' OR user_id = $1) AND ($2 = '' OR id > $2) \
         ORDER BY time ASC, id ASC LIMIT {}",
        dialect().cast_bigint_param(3),
        tbl = detail_table,
    );
    let rows = client
        .query(&sql, &[&filter_user, &id, &count])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "user".to_string(),
                    Value::String(row.get::<_, Option<String>>("user_id").unwrap_or_default()),
                ),
                (
                    "time".to_string(),
                    Value::String(row.get::<_, Option<String>>("time").unwrap_or_default()),
                ),
                (
                    "checkinType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("checkin_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "locationResult".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("location_result")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "sourceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("source_type")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// 统计重算：从明细表按人聚合刷新 person_month 统计表（先删后插的真实 SQL 聚合）。
async fn ddqy_statistic_person_trigger(
    pool: &Pool,
    detail_table: &str,
    stat_table: &str,
    year: &str,
    month: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if year.trim().len() != 4 || month.trim().len() != 2 {
        return Err(AppError::BadRequest(
            "year must be yyyy and month must be MM".to_string(),
        ));
    }
    let client = shared::db::acquire(pool).await?;

    let delete_sql = format!(
        "DELETE FROM {st} WHERE statistic_year = $1 AND statistic_month = $2",
        st = stat_table
    );
    client
        .execute(&delete_sql, &[&year, &month])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let insert_sql = format!(
        "INSERT INTO {st} (id, o2_user, o2_unit, statistic_year, statistic_month, \
         work_day_count, on_duty_times, off_duty_times, result_normal, late_times, not_signed_count, create_time, update_time) \
         SELECT 'pm-' || d.user_id || '-' || $1 || $2 AS id, \
                d.user_id, \
                MAX(d.group_id), \
                $1, $2, \
                COUNT(*), \
                SUM(CASE WHEN d.checkin_type LIKE '%上%' THEN 1 ELSE 0 END), \
                SUM(CASE WHEN d.checkin_type LIKE '%下%' THEN 1 ELSE 0 END), \
                SUM(CASE WHEN d.location_result = 'Normal' THEN 1 ELSE 0 END), \
                SUM(CASE WHEN d.location_result = 'SeriousLate' THEN 1 ELSE 0 END), \
                0, NOW(), NOW() \
         FROM {dt} d \
         WHERE SUBSTRING(d.time, 1, 4) = $1 AND SUBSTRING(d.time, 6, 2) = $2 AND d.user_id IS NOT NULL \
         GROUP BY d.user_id",
        st = stat_table,
        dt = detail_table,
    );
    let n = client
        .execute(&insert_sql, &[&year, &month])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("value".to_string(), Value::Bool(true)),
            (
                "rowsRecalculated".to_string(),
                Value::Number(serde_json::Number::from(n as i64)),
            ),
        ]),
    ))))
}

/// 统计重算：按日聚合刷新 unit_day 统计表（o2_unit 以考勤组 group_id 为键）。
async fn ddqy_statistic_unit_day_trigger(
    pool: &Pool,
    detail_table: &str,
    stat_table: &str,
    month_table: &str,
    year: &str,
    month: &str,
    day: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if year.trim().len() != 4 || month.trim().len() != 2 || day.trim().len() != 2 {
        return Err(AppError::BadRequest(
            "year/month/day must be yyyy/MM/dd".to_string(),
        ));
    }
    let client = shared::db::acquire(pool).await?;
    let date = format!("{}-{}-{}", year, month, day);

    let delete_sql = format!(
        "DELETE FROM {st} WHERE statistic_year = $1 AND statistic_month = $2 AND statistic_date = $3",
        st = stat_table
    );
    client
        .execute(&delete_sql, &[&year, &month, &date])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let insert_sql = format!(
        "INSERT INTO {st} (id, o2_unit, statistic_year, statistic_month, statistic_date, \
         on_duty_times, off_duty_times, result_normal, late_times, create_time, update_time) \
         SELECT 'ud-' || COALESCE(d.group_id, 'none') || '-' || $3 AS id, \
                COALESCE(d.group_id, ''), \
                $1, $2, $3, \
                SUM(CASE WHEN d.checkin_type LIKE '%上%' THEN 1 ELSE 0 END), \
                SUM(CASE WHEN d.checkin_type LIKE '%下%' THEN 1 ELSE 0 END), \
                SUM(CASE WHEN d.location_result = 'Normal' THEN 1 ELSE 0 END), \
                SUM(CASE WHEN d.location_result = 'SeriousLate' THEN 1 ELSE 0 END), \
                NOW(), NOW() \
         FROM {dt} d \
         WHERE SUBSTRING(d.time, 1, 4) = $1 AND SUBSTRING(d.time, 6, 2) = $2 AND SUBSTRING(d.time, 9, 2) = $4 \
         GROUP BY d.group_id",
        st = stat_table,
        dt = detail_table,
    );
    let n = client
        .execute(&insert_sql, &[&year, &month, &date, &day])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    // 月表与日表同源（同一 detail_table）：每次按整月明细全量重算再 upsert，
    // 所以重跑任意一天都幂等，不会累加。
    // 月键统一存未补零数字文本（"8"），与 statisticshow 的既有口径及前端
    // String(getMonth()+1) 的读法一致；明细 time 是补零格式，WHERE 仍用原始 MM。
    let month_num: u32 = month
        .trim()
        .parse()
        .map_err(|_| AppError::BadRequest("month must be 1..12".to_string()))?;
    if !(1..=12).contains(&month_num) {
        return Err(AppError::BadRequest("month must be 1..12".to_string()));
    }
    let month_key = month_num.to_string();
    let month_upsert_sql = format!(
        "INSERT INTO {mt} (id, o2_unit, statistic_year, statistic_month, work_day_count, \
         on_duty_times, off_duty_times, result_normal, late_times, create_time, update_time) \
         SELECT 'um-' || COALESCE(d.group_id, 'none') || '-' || $1 || '-' || $3, \
                COALESCE(d.group_id, ''), $1, $3, \
                COUNT(DISTINCT SUBSTRING(d.time, 1, 10)), \
                SUM(CASE WHEN d.checkin_type LIKE '%上%' THEN 1 ELSE 0 END), \
                SUM(CASE WHEN d.checkin_type LIKE '%下%' THEN 1 ELSE 0 END), \
                SUM(CASE WHEN d.location_result = 'Normal' THEN 1 ELSE 0 END), \
                SUM(CASE WHEN d.location_result = 'SeriousLate' THEN 1 ELSE 0 END), \
                NOW()::text, NOW()::text \
         FROM {dt} d \
         WHERE SUBSTRING(d.time, 1, 4) = $1 AND SUBSTRING(d.time, 6, 2) = $2 \
         GROUP BY d.group_id \
         ON CONFLICT (id) DO UPDATE SET o2_unit = EXCLUDED.o2_unit, \
             work_day_count = EXCLUDED.work_day_count, \
             on_duty_times = EXCLUDED.on_duty_times, \
             off_duty_times = EXCLUDED.off_duty_times, \
             result_normal = EXCLUDED.result_normal, \
             late_times = EXCLUDED.late_times, \
             update_time = EXCLUDED.update_time",
        mt = month_table,
        dt = detail_table,
    );
    let m = client
        .execute(&month_upsert_sql, &[&year, &month, &month_key])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("value".to_string(), Value::Bool(true)),
            (
                "rowsRecalculated".to_string(),
                Value::Number(serde_json::Number::from(n as i64)),
            ),
            (
                "monthRowsRecalculated".to_string(),
                Value::Number(serde_json::Number::from(m as i64)),
            ),
        ]),
    ))))
}

async fn stat_person_month_query(
    pool: &Pool,
    stat_table: &str,
    person: Option<&str>,
    year: &str,
    month: &str,
    unit_filter: Option<&str>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;

    let sql = format!(
        "SELECT id, o2_user, o2_unit, statistic_year, statistic_month, work_day_count, on_duty_times, off_duty_times, \
         result_normal, late_times, serious_late_times, leave_early_times, absenteeism_times, not_signed_count \
         FROM {st} WHERE ($1 = '' OR o2_user = $1) AND statistic_year = $2 AND statistic_month = $3 AND ($4 = '' OR o2_unit = $4)",
        st = stat_table
    );
    let empty = "";
    let person_v = person.unwrap_or(empty);
    let unit = unit_filter.unwrap_or(empty);
    let rows = client
        .query(&sql, &[&person_v, &year, &month, &unit])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(stat_row_to_value).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

async fn stat_unit_month_query(
    pool: &Pool,
    stat_table: &str,
    unit: &str,
    year: &str,
    month: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(pool).await?;

    // qywx unit 粒度表无 o2_user 列（dd 同名单元表有——schema 不对称，2026-11-03 O10 实证
    // 42703 → 500）；unit 聚合本就无 person 语义，SELECT 去掉该列。
    let sql = format!(
        "SELECT id, o2_unit, statistic_year, statistic_month, work_day_count, on_duty_times, off_duty_times, \
         result_normal, late_times, serious_late_times, leave_early_times, absenteeism_times, not_signed_count \
         FROM {st} WHERE o2_unit = $1 AND statistic_year = $2 AND statistic_month = $3",
        st = stat_table
    );
    let rows = client
        .query(&sql, &[&unit, &year, &month])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(stat_row_to_value).collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

fn stat_row_to_value(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    fn num(row: &deadpool_postgres::tokio_postgres::Row, col: &str) -> Value {
        match row.try_get::<_, Option<i64>>(col) {
            Ok(v) => Value::Number(serde_json::Number::from(v.unwrap_or(0))),
            Err(_) => Value::Number(serde_json::Number::from(0)),
        }
    }
    Value::Object(serde_json::Map::from_iter([
        (
            "id".to_string(),
            Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
        ),
        (
            "o2User".to_string(),
            // unit 粒度表无 o2_user 列（见 stat_unit_month_query）：try_get 容错，person 表照常读出。
            Value::String(
                row.try_get::<_, Option<String>>("o2_user")
                    .ok()
                    .flatten()
                    .unwrap_or_default(),
            ),
        ),
        (
            "o2Unit".to_string(),
            Value::String(row.get::<_, Option<String>>("o2_unit").unwrap_or_default()),
        ),
        (
            "statisticYear".to_string(),
            Value::String(
                row.get::<_, Option<String>>("statistic_year")
                    .unwrap_or_default(),
            ),
        ),
        (
            "statisticMonth".to_string(),
            Value::String(
                row.get::<_, Option<String>>("statistic_month")
                    .unwrap_or_default(),
            ),
        ),
        ("workDayCount".to_string(), num(row, "work_day_count")),
        ("onDutyTimes".to_string(), num(row, "on_duty_times")),
        ("offDutyTimes".to_string(), num(row, "off_duty_times")),
        ("resultNormal".to_string(), num(row, "result_normal")),
        ("lateTimes".to_string(), num(row, "late_times")),
        (
            "seriousLateTimes".to_string(),
            num(row, "serious_late_times"),
        ),
        ("leaveEarlyTimes".to_string(), num(row, "leave_early_times")),
        (
            "absenteeismTimes".to_string(),
            num(row, "absenteeism_times"),
        ),
        ("notSignedCount".to_string(), num(row, "not_signed_count")),
    ]))
}

// ── dingding 端点（8 个） ──────────────────────────────────────────

/// DELETE /attendance/assemble/control/dingding/all
pub async fn dingding_delete_all(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    ddqy_delete_all(&pool, "x_attendance_dingding_detail", "dingding", &session).await
}

/// GET /attendance/assemble/control/dingding/sync/from/{from}/to/{to}/start
pub async fn dingding_sync_start(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((from, to)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // ddqy_sync_start 往 x_attendance_sync_record 插一条 status='成功' 的同步记录，
    // 而该表连 creator 列都没有（无法按归属量），且同族 delete_all / statistic_* 全部走管理员档 ⇒ admin 档。
    // （说明文刻意不写门名：尺子按体内文本判门禁，注释里的门名会被当成门，见审计账本尺子缺陷 26。）
    require_admin_opt(&pool, session.as_deref()).await?;
    ddqy_sync_start(&pool, "dingding", &from, &to).await
}

/// GET /attendance/assemble/control/dingding/sync/list
pub async fn dingding_sync_list(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    ddqy_sync_list(&pool, "dingding").await
}

/// PUT /attendance/assemble/control/dingding/attendance/list/{id}/next/{count}
pub async fn dingding_attendance_list_next(
    pool: Extension<Pool>,
    Path((id, count)): Path<(String, i64)>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    ddqy_attendance_list_next(&pool, "x_attendance_dingding_detail", &id, count, body).await
}

/// GET /attendance/assemble/control/dingding/statistic/person/year/{year}/month/{month}
pub async fn dingding_statistic_person_trigger(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((year, month)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    ddqy_statistic_person_trigger(
        &pool,
        "x_attendance_dingding_detail",
        "x_attendance_statistic_dd_person_month",
        &year,
        &month,
    )
    .await
}

/// GET /attendance/assemble/control/dingding/statistic/unit/year/{year}/month/{month}/day/{day}
pub async fn dingding_statistic_unit_day_trigger(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((year, month, day)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    ddqy_statistic_unit_day_trigger(
        &pool,
        "x_attendance_dingding_detail",
        "x_attendance_statistic_dd_unit_day",
        "x_attendance_statistic_dd_unit_month",
        &year,
        &month,
        &day,
    )
    .await
}

/// GET /attendance/assemble/control/dingdingstatistic/person/{person}/{year}/{month}
pub async fn dingdingstatistic_person(
    pool: Extension<Pool>,
    Path((person, year, month)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    stat_person_month_query(
        &pool,
        "x_attendance_statistic_dd_person_month",
        Some(&person),
        &year,
        &month,
        None,
    )
    .await
}

/// GET /attendance/assemble/control/dingdingstatistic/person/unit/{unit}/{year}/{month}
pub async fn dingdingstatistic_person_unit(
    pool: Extension<Pool>,
    Path((unit, year, month)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 既定语义：查该部门下人员月份统计；本 schema 中 person 维度以 o2_unit 过滤实现
    stat_person_month_query(
        &pool,
        "x_attendance_statistic_dd_person_month",
        None,
        &year,
        &month,
        Some(&unit),
    )
    .await
}

/// GET /attendance/assemble/control/dingdingstatistic/unit/{unit}/{year}/{month}
pub async fn dingdingstatistic_unit(
    pool: Extension<Pool>,
    Path((unit, year, month)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    // 优先月度统计表；无月度行时回退日粒度聚合行（同表族真实数据）
    let sql = "SELECT id, o2_user, o2_unit, statistic_year, statistic_month, work_day_count, on_duty_times, off_duty_times, \
               result_normal, late_times, serious_late_times, leave_early_times, absenteeism_times, not_signed_count \
               FROM x_attendance_statistic_dd_unit_month WHERE o2_unit = $1 AND statistic_year = $2 AND statistic_month = $3";
    let mut rows = client
        .query(sql, &[&unit, &year, &month])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if rows.is_empty() {
        rows = client
            .query(
                "SELECT id, o2_user, o2_unit, statistic_year, statistic_month, work_day_count, on_duty_times, off_duty_times, \
                 result_normal, late_times, serious_late_times, leave_early_times, absenteeism_times, not_signed_count \
                 FROM x_attendance_statistic_dd_unit_day WHERE o2_unit = $1 AND statistic_year = $2 AND statistic_month = $3",
                &[&unit, &year, &month],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }

    let data: Vec<Value> = rows.iter().map(stat_row_to_value).collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

// ── qywx 端点（8 个，与 dingding 同构） ────────────────────────────

/// DELETE /attendance/assemble/control/qywx/all
pub async fn qywx_delete_all(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    ddqy_delete_all(&pool, "x_attendance_qywx_detail", "qywx", &session).await
}

/// GET /attendance/assemble/control/qywx/sync/from/{from}/to/{to}/start
pub async fn qywx_sync_start(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path((from, to)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 与 dingding_sync_start 同一把 helper、同一档：见那里的 admin 档理由（sync_record 无归属列）。
    require_admin_opt(&pool, session.as_deref()).await?;
    ddqy_sync_start(&pool, "qywx", &from, &to).await
}

/// GET /attendance/assemble/control/qywx/sync/list
pub async fn qywx_sync_list(pool: Extension<Pool>) -> Result<Json<ActionResult<Value>>, AppError> {
    ddqy_sync_list(&pool, "qywx").await
}

/// PUT /attendance/assemble/control/qywx/attendance/list/{id}/next/{count}
pub async fn qywx_attendance_list_next(
    pool: Extension<Pool>,
    Path((id, count)): Path<(String, i64)>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    ddqy_attendance_list_next(&pool, "x_attendance_qywx_detail", &id, count, body).await
}

/// GET /attendance/assemble/control/qywx/statistic/person/year/{year}/month/{month}
pub async fn qywx_statistic_person_trigger(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((year, month)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    ddqy_statistic_person_trigger(
        &pool,
        "x_attendance_qywx_detail",
        "x_attendance_statistic_qywx_person_month",
        &year,
        &month,
    )
    .await
}

/// GET /attendance/assemble/control/qywx/statistic/unit/year/{year}/month/{month}/day/{day}
pub async fn qywx_statistic_unit_day_trigger(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((year, month, day)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    ddqy_statistic_unit_day_trigger(
        &pool,
        "x_attendance_qywx_detail",
        "x_attendance_statistic_qywx_unit_day",
        "x_attendance_statistic_qywx_unit_month",
        &year,
        &month,
        &day,
    )
    .await
}

/// GET /attendance/assemble/control/qywxstatistic/person/{person}/{year}/{month}
pub async fn qywxstatistic_person(
    pool: Extension<Pool>,
    Path((person, year, month)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    stat_person_month_query(
        &pool,
        "x_attendance_statistic_qywx_person_month",
        Some(&person),
        &year,
        &month,
        None,
    )
    .await
}

/// GET /attendance/assemble/control/qywxstatistic/person/unit/{unit}/{year}/{month}
pub async fn qywxstatistic_person_unit(
    pool: Extension<Pool>,
    Path((unit, year, month)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    stat_person_month_query(
        &pool,
        "x_attendance_statistic_qywx_person_month",
        None,
        &year,
        &month,
        Some(&unit),
    )
    .await
}

/// GET /attendance/assemble/control/qywxstatistic/unit/{unit}/{year}/{month}
pub async fn qywxstatistic_unit(
    pool: Extension<Pool>,
    Path((unit, year, month)): Path<(String, String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    stat_unit_month_query(
        &pool,
        "x_attendance_statistic_qywx_unit_month",
        &unit,
        &year,
        &month,
    )
    .await
}

// ── v2 appeal（8 个） ──────────────────────────────────────────────
// 状态常量对齐 AttendanceV2AppealInfo：0 待处理 / 1 审批中 / 2 通过 /
// 3 不通过 / 4 管理员已处理。

/// POST /attendance/assemble/control/v2/appeal/list/{page}/size/{size}
pub async fn v2_appeal_list_page_size(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((page, size)): Path<(i64, i64)>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let (limit, offset) = json_page(page, size)?;
    let client = shared::db::acquire(&pool).await?;

    // 非 admin 只能查看本人申诉记录（IDOR 读过滤）
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let filter_user = if admin {
        body.as_ref()
            .map(|Json(b)| {
                b.get("user")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string()
            })
            .unwrap_or_default()
    } else {
        session.person_unique.clone()
    };

    let d = dialect();
    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_attendance_v2_appeal_info WHERE ($1 = '' OR user_id = $1)",
            &[&filter_user],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    let sql = format!(
        "SELECT id, record_id, user_id, record_date_string, start_time, end_time, reason, status, job_id \
         FROM x_attendance_v2_appeal_info WHERE ($1 = '' OR user_id = $1) \
         ORDER BY create_time DESC LIMIT {} OFFSET {}",
        d.cast_bigint_param(2),
        d.cast_bigint_param(3),
    );
    let rows = client
        .query(&sql, &[&filter_user, &limit, &offset])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            (
                "data".to_string(),
                Value::Array(rows.iter().map(v2_appeal_row).collect()),
            ),
        ]),
    ))))
}

fn v2_appeal_row(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        (
            "id".to_string(),
            Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
        ),
        (
            "recordId".to_string(),
            Value::String(
                row.get::<_, Option<String>>("record_id")
                    .unwrap_or_default(),
            ),
        ),
        (
            "userId".to_string(),
            Value::String(row.get::<_, Option<String>>("user_id").unwrap_or_default()),
        ),
        (
            "recordDateString".to_string(),
            Value::String(
                row.get::<_, Option<String>>("record_date_string")
                    .unwrap_or_default(),
            ),
        ),
        (
            "startTime".to_string(),
            Value::String(
                row.get::<_, Option<String>>("start_time")
                    .unwrap_or_default(),
            ),
        ),
        (
            "endTime".to_string(),
            Value::String(row.get::<_, Option<String>>("end_time").unwrap_or_default()),
        ),
        (
            "reason".to_string(),
            Value::String(row.get::<_, Option<String>>("reason").unwrap_or_default()),
        ),
        (
            "status".to_string(),
            Value::Number(serde_json::Number::from(
                row.get::<_, Option<i32>>("status").unwrap_or(0),
            )),
        ),
        (
            "jobId".to_string(),
            Value::String(row.get::<_, Option<String>>("job_id").unwrap_or_default()),
        ),
    ]))
}

/// POST /attendance/assemble/control/v2/appeal/list/manager/{page}/size/{size}
pub async fn v2_appeal_manager_list_page_size(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((page, size)): Path<(i64, i64)>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;

    let (limit, offset) = json_page(page, size)?;
    let client = shared::db::acquire(&pool).await?;

    let filter_status = body
        .as_ref()
        .map(|Json(b)| {
            b.get("status")
                .and_then(|v| v.as_i64())
                .unwrap_or(-1)
                .to_string()
        })
        .unwrap_or_else(|| "-1".to_string());

    let d = dialect();
    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) FROM x_attendance_v2_appeal_info WHERE ($1 = '-1' OR status = CAST($1 AS INTEGER))",
            &[&filter_status],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get(0);

    let sql = format!(
        "SELECT id, record_id, user_id, record_date_string, start_time, end_time, reason, status, job_id \
         FROM x_attendance_v2_appeal_info WHERE ($1 = '-1' OR status = CAST($1 AS INTEGER)) \
         ORDER BY create_time DESC LIMIT {} OFFSET {}",
        d.cast_bigint_param(2),
        d.cast_bigint_param(3),
    );
    let rows = client
        .query(&sql, &[&filter_status, &limit, &offset])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            (
                "data".to_string(),
                Value::Array(rows.iter().map(v2_appeal_row).collect()),
            ),
        ]),
    ))))
}

/// GET /attendance/assemble/control/v2/appeal/{id}
pub async fn v2_appeal_get(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT id, record_id, user_id, record_date_string, start_time, end_time, reason, status, job_id \
                 FROM x_attendance_v2_appeal_info WHERE id = $1 AND {}",
                owner_scope(&["user_id"], "$2")
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(v2_appeal_row(&row)))),
        None => {
            if owned_read_row_exists(&client, "x_attendance_v2_appeal_info", &id).await? {
                return Err(AppError::Forbidden);
            }
            Ok(Json(ActionResult::error("appeal not found")))
        }
    }
}

async fn appeal_owner_gate(
    pool: &Pool,
    session: &shared::session::Session,
    id: &str,
) -> Result<Option<deadpool_postgres::tokio_postgres::Row>, AppError> {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT id, record_id, user_id, record_date_string, start_time, end_time, reason, status, job_id, creator_person \
             FROM x_attendance_v2_appeal_info WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let Some(row) = row else { return Ok(None) };

    let owner: String = row
        .get::<_, Option<String>>("creator_person")
        .unwrap_or_default();
    shared::middleware::require_owner(pool, session, &owner).await?;
    Ok(Some(row))
}

/// GET /attendance/assemble/control/v2/appeal/{id}/manager/status
pub async fn v2_appeal_manager_status(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;
    let client = shared::db::acquire(&pool).await?;

    // 管理员处理异常数据为正常：status=4(END_BY_ADMIN)，记录操作人
    let n = client
        .execute(
            "UPDATE x_attendance_v2_appeal_info SET status = $2, update_status_admin_person = $3, update_time = NOW() WHERE id = $1",
            &[&id, &4i32, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if n == 0 {
        return Ok(Json(ActionResult::error("appeal not found")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "status".to_string(),
                Value::Number(serde_json::Number::from(4)),
            ),
        ]),
    ))))
}

/// GET /attendance/assemble/control/v2/appeal/{id}/start/check
pub async fn v2_appeal_start_check(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT user_id, status FROM x_attendance_v2_appeal_info WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let Some(row) = row else {
        return Ok(Json(ActionResult::error("appeal not found")));
    };

    // ExceptionPersonNotEqual：仅本人可发起申诉
    let owner: String = row.get::<_, Option<String>>("user_id").unwrap_or_default();
    if owner != session.person_unique {
        return Err(AppError::Forbidden);
    }

    let status: i32 = row.get::<_, Option<i32>>("status").unwrap_or(0);
    let can_start = status == 0;
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("value".to_string(), Value::Bool(can_start)),
            (
                "message".to_string(),
                Value::String(if can_start {
                    String::new()
                } else {
                    "申诉数据已进入流程，不能重复发起".to_string()
                }),
            ),
        ]),
    ))))
}

/// POST /attendance/assemble/control/v2/appeal/{id}/start/process
pub async fn v2_appeal_start_process(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if appeal_owner_gate(&pool, &session, &id).await?.is_none() {
        return Ok(Json(ActionResult::error("appeal not found")));
    }
    let client = shared::db::acquire(&pool).await?;

    let job_id = json_str(&payload, "jobId");
    if job_id.is_empty() {
        return Err(AppError::BadRequest("jobId is required".to_string()));
    }

    // 启动流程后修改状态：0 待处理 → 1 审批中
    let n = client
        .execute(
            "UPDATE x_attendance_v2_appeal_info SET status = $2, job_id = $3, update_time = NOW() WHERE id = $1 AND status = $4",
            &[&id, &1i32, &job_id, &0i32],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if n == 0 {
        return Ok(Json(ActionResult::error("appeal not in expected state")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("jobId".to_string(), Value::String(job_id)),
            (
                "status".to_string(),
                Value::Number(serde_json::Number::from(1)),
            ),
        ]),
    ))))
}

/// GET /attendance/assemble/control/v2/appeal/{id}/reset/status
pub async fn v2_appeal_reset_status(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if appeal_owner_gate(&pool, &session, &id).await?.is_none() {
        return Ok(Json(ActionResult::error("appeal not found")));
    }
    let client = shared::db::acquire(&pool).await?;

    // 还原数据状态，清除流程关联
    let n = client
        .execute(
            "UPDATE x_attendance_v2_appeal_info SET status = $2, job_id = NULL, send_status = FALSE, update_time = NOW() WHERE id = $1 AND status = $3",
            &[&id, &0i32, &1i32],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if n == 0 {
        return Ok(Json(ActionResult::error("appeal not in expected state")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "status".to_string(),
                Value::Number(serde_json::Number::from(0)),
            ),
        ]),
    ))))
}

/// POST /attendance/assemble/control/v2/appeal/{id}/end/process
pub async fn v2_appeal_end_process(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if appeal_owner_gate(&pool, &session, &id).await?.is_none() {
        return Ok(Json(ActionResult::error("appeal not found")));
    }
    let client = shared::db::acquire(&pool).await?;

    // 流程结束后回填：审批结果只允许 2(通过)/3(不通过)
    let end_status = payload.get("status").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;
    if end_status != 2 && end_status != 3 {
        return Err(AppError::BadRequest(
            "status must be 2 (agree) or 3 (disagree)".to_string(),
        ));
    }
    let job_id = json_opt_str(&payload, "jobId");

    let n = client
        .execute(
            "UPDATE x_attendance_v2_appeal_info SET status = $2, job_id = COALESCE($3, job_id), update_time = NOW() WHERE id = $1 AND status = $4",
            &[&id, &end_status, &job_id, &1i32],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if n == 0 {
        return Ok(Json(ActionResult::error("appeal not in expected state")));
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            (
                "status".to_string(),
                Value::Number(serde_json::Number::from(end_status)),
            ),
        ]),
    ))))
}

// ── v2 detail（4 个） ──────────────────────────────────────────────

/// GET /attendance/assemble/control/v2/detail/rebuild/person/{person}/date/{date}
///
/// t208：按当日打卡记录真汇总，不再无脑写 init：
/// - 有 checkIn 且有 checkOut → normal；
/// - 有 checkIn 无 checkOut → init（当日流程未完成，既不判正常也不判缺卡）；
/// - 无 checkIn → nonesign；
/// - 当日无任何打卡记录 → 不写行，返回 {value:true, detailId:null, reason:...}。
pub async fn v2_detail_rebuild_person_date(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((person, date)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;

    let person = person.trim();
    let date = date.trim();
    if person.is_empty()
        || date.len() != 10
        || date.as_bytes().get(4) != Some(&b'-')
        || date.as_bytes().get(7) != Some(&b'-')
    {
        return Err(AppError::BadRequest(
            "person and date(yyyy-MM-dd) are required".to_string(),
        ));
    }

    let client = shared::db::acquire(&pool).await?;
    client
        .execute(
            "DELETE FROM x_attendance_detail WHERE person_id = $1 AND date = $2",
            &[&person, &date],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let records = client
        .query(
            "SELECT check_in_type, create_time FROM x_attendance_v2_checkin_record \
             WHERE user_id = $1 AND record_date_string = $2",
            &[&person, &date],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut has_check_in = false;
    let mut has_check_out = false;
    for rec in records.iter() {
        let kind: String = rec
            .get::<_, Option<String>>("check_in_type")
            .unwrap_or_default();
        if kind.eq_ignore_ascii_case("checkIn") {
            has_check_in = true;
        } else if kind.eq_ignore_ascii_case("checkOut") {
            has_check_out = true;
        }
    }
    if records.is_empty() {
        return Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("value".to_string(), Value::Bool(true)),
                ("detailId".to_string(), Value::Null),
                (
                    "reason".to_string(),
                    Value::String("当日无打卡记录，未生成考勤明细".to_string()),
                ),
            ]),
        ))));
    }
    let status = if has_check_in && has_check_out {
        "normal"
    } else if has_check_in {
        "init"
    } else {
        "nonesign"
    };

    let new_id = uuid::Uuid::new_v4().to_string();
    client
        .execute(
            "INSERT INTO x_attendance_detail (id, person_id, date, status, creator_person, creator, create_time, update_time) \
             VALUES ($1, $2, $3, $4, $5, $6, NOW(), NOW())",
            &[&new_id, &person, &date, &status, &session.person_unique, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("value".to_string(), Value::Bool(true)),
            ("detailId".to_string(), Value::String(new_id)),
        ]),
    ))))
}

/// GET /attendance/assemble/control/v2/detail/statistic/{detailId}/list/record
pub async fn v2_detail_statistic_record_list(
    pool: Extension<Pool>,
    Path(detail_id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    // 先定位 detail（人 + 日期），再查该人当日打卡记录
    let detail = client
        .query_opt(
            "SELECT person_id, date FROM x_attendance_detail WHERE id = $1",
            &[&detail_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let Some(detail) = detail else {
        return Ok(Json(ActionResult::error("detail not found")));
    };
    let person: String = detail
        .get::<_, Option<String>>("person_id")
        .unwrap_or_default();
    let date: String = detail.get::<_, Option<String>>("date").unwrap_or_default();
    let pattern = format!("{}%", date);

    let rows = client
        .query(
            "SELECT id, user_id, check_in_time, check_out_time, status, create_time \
             FROM x_attendance_record WHERE user_id = $1 AND check_in_time LIKE $2 ORDER BY check_in_time ASC LIMIT 100",
            &[&person, &pattern],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "userId".to_string(),
                    Value::String(row.get::<_, Option<String>>("user_id").unwrap_or_default()),
                ),
                (
                    "checkInTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("check_in_time")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "checkOutTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("check_out_time")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// 聚合统计公共实现：按状态汇总 detail 行数。
async fn detail_statistic_aggregate(
    pool: &Pool,
    filter_person: &str,
    filter_start: &str,
    filter_end: &str,
) -> Result<Vec<Value>, AppError> {
    let client = shared::db::acquire(pool).await?;

    let rows = client
        .query(
            "SELECT COALESCE(status, '') AS status, COUNT(*) AS cnt \
             FROM x_attendance_detail \
             WHERE ($1 = '' OR person_id = $1) \
               AND ($2 = '' OR date >= $2) AND ($3 = '' OR date <= $3) \
             GROUP BY COALESCE(status, '') ORDER BY status",
            &[&filter_person, &filter_start, &filter_end],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
                (
                    "count".to_string(),
                    Value::Number(serde_json::Number::from(row.get::<_, i64>("cnt"))),
                ),
            ]))
        })
        .collect())
}

/// POST /attendance/assemble/control/v2/detail/statistic/filter
pub async fn v2_detail_statistic_filter(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let empty = String::new();
    let (mut filter_person, filter_start, filter_end) = extract_stat_filter(body.as_ref(), &empty);
    // 非 admin 只能聚合本人考勤明细（IDOR 读过滤）
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    if !admin {
        filter_person = session.person_unique.clone();
    }

    let data =
        detail_statistic_aggregate(&pool, &filter_person, &filter_start, &filter_end).await?;

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// POST /attendance/assemble/control/v2/detail/statistic/export/filter
pub async fn v2_detail_statistic_export_filter(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let empty = String::new();
    let (mut filter_person, filter_start, filter_end) = extract_stat_filter(body.as_ref(), &empty);
    // 非 admin 只能导出本人考勤明细（IDOR 读过滤）
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    if !admin {
        filter_person = session.person_unique.clone();
    }

    let data =
        detail_statistic_aggregate(&pool, &filter_person, &filter_start, &filter_end).await?;
    let export_flag = uuid::Uuid::new_v4().to_string();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("exportFlag".to_string(), Value::String(export_flag)),
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

fn extract_stat_filter(body: Option<&Json<Value>>, empty: &String) -> (String, String, String) {
    let get = |key: &str| -> String {
        body.and_then(|Json(b)| b.get(key))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let _ = empty;
    (get("person"), get("startDate"), get("endDate"))
}

// ── v2 group rebuild（1 个）+ groupschedule（4 个） ────────────────

/// GET /attendance/assemble/control/v2/group/rebuild/detail/group/{groupId}/date/{date}
pub async fn v2_group_rebuild_detail_group_date(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((group_id, date)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;

    let date = date.trim();
    if group_id.trim().is_empty() || date.len() != 10 {
        return Err(AppError::BadRequest(
            "groupId and date(yyyy-MM-dd) are required".to_string(),
        ));
    }

    let mut client = shared::db::acquire(&pool).await?;

    let group = client
        .query_opt(
            "SELECT participate_list, status FROM x_attendance_v2_group WHERE id = $1",
            &[&group_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let Some(group) = group else {
        return Ok(Json(ActionResult::error("attendance group not found")));
    };

    // 手动考勤组才允许重算（status_auto 校验）
    let status: i32 = group.get::<_, Option<i32>>("status").unwrap_or(1);
    if status == 999 {
        return Ok(Json(ActionResult::error("auto group cannot be rebuilt")));
    }

    let mut participate: Vec<String> = group
        .get::<_, Option<String>>("participate_list")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    if participate.is_empty() {
        return Ok(Json(ActionResult::error("group has no participants")));
    }

    // 批量重算（2026-10-24）：曾经的逐人「DELETE+INSERT」= 2N 次串行往返。
    // date 对全员相同 ⇒ DELETE 用 `person_id = ANY($2)` 一条完成；
    // INSERT 用多行 VALUES。原子性不变（同一个 tx），中途失败照旧整体回滚。
    //
    // 两个口径细节（与逐条版逐位一致）：
    //   1. participate_list 是逗号串，**可能含重复 person**。逐条版对重复项
    //      是「删旧+插新」互相抵消、终态 1 行；一次性多行 INSERT 会写成 N 行
    //      ⇒ 批插前先去重（保序）。
    //   2. personsRebuilt 按**去重前**的原始长度计——逐条版就是这个口径。
    let persons_rebuilt = participate.len();
    let mut seen = std::collections::HashSet::new();
    participate.retain(|p| seen.insert(p.clone()));

    let tx = client.transaction().await?;
    tx.execute(
        "DELETE FROM x_attendance_detail WHERE date = $1 AND person_id = ANY($2)",
        &[&date, &participate],
    )
    .await
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    use deadpool_postgres::tokio_postgres::types::ToSql;
    // 每行 5 个参数（id / person_id / date / creator_person / creator）；
    // status 与两个时间戳是 SQL 字面量，不占参数位。
    // P1-1：归属事实**两列同写**（`creator` 与 `creator_person` 落同一个会话身份）。
    const ROW_PARAMS: usize = 5;
    for chunk in participate.chunks(65535 / ROW_PARAMS) {
        let mut values_sql = Vec::with_capacity(chunk.len());
        let mut params: Vec<Box<dyn ToSql + Sync + Send>> =
            Vec::with_capacity(chunk.len() * ROW_PARAMS);
        for person in chunk {
            // 占位符全局连续，不按行重置——否则参数错位且不报错。
            let base = params.len() + 1;
            values_sql.push(format!(
                "(${}, ${}, ${}, 'init', ${}, ${}, NOW(), NOW())",
                base,
                base + 1,
                base + 2,
                base + 3,
                base + 4
            ));
            params.push(Box::new(uuid::Uuid::new_v4().to_string()));
            params.push(Box::new(person.clone()));
            params.push(Box::new(date.to_string()));
            params.push(Box::new(session.person_unique.clone()));
            params.push(Box::new(session.person_unique.clone()));
        }
        let sql = format!(
            "INSERT INTO x_attendance_detail \
             (id, person_id, date, status, creator_person, creator, create_time, update_time) \
             VALUES {}",
            values_sql.join(", ")
        );
        let refs: Vec<&(dyn ToSql + Sync)> = params
            .iter()
            .map(|v| v.as_ref() as &(dyn ToSql + Sync))
            .collect();
        tx.execute(&sql, &refs)
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    }
    tx.commit().await?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("value".to_string(), Value::Bool(true)),
            (
                "personsRebuilt".to_string(),
                Value::Number(serde_json::Number::from(persons_rebuilt as i64)),
            ),
        ]),
    ))))
}

/// POST /attendance/assemble/control/v2/groupschedule
pub async fn v2_groupschedule_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;

    let group_id = json_str(&payload, "groupId");
    let user_id = normalize_key(&json_str(&payload, "userId"));
    let month = json_str(&payload, "scheduleMonthString");
    let date_str = json_str(&payload, "scheduleDateString");
    let shift_id = json_str(&payload, "shiftId");

    if group_id.trim().is_empty() || user_id.is_empty() || date_str.is_empty() {
        return Err(AppError::BadRequest(
            "groupId/userId/scheduleDateString are required".to_string(),
        ));
    }

    let client = shared::db::acquire(&pool).await?;

    // 归一化查重：同组同人同日已有排班 → 更新班次而非插入重复行；
    // 班次相同则幂等返回 duplicated=true
    let existing = client
        .query_opt(
            "SELECT id, shift_id FROM x_attendance_v2_group_schedule \
             WHERE group_id = $1 AND user_id = $2 AND schedule_date_string = $3",
            &[&group_id, &user_id, &date_str],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match existing {
        Some(row) => {
            let exist_id: String = row.get("id");
            let exist_shift: String = row.get::<_, Option<String>>("shift_id").unwrap_or_default();
            if exist_shift == shift_id {
                return Ok(Json(ActionResult::success(Value::Object(
                    serde_json::Map::from_iter([
                        ("id".to_string(), Value::String(exist_id)),
                        ("duplicated".to_string(), Value::Bool(true)),
                    ]),
                ))));
            }
            client
                .execute(
                    "UPDATE x_attendance_v2_group_schedule SET shift_id = $2, update_time = NOW() WHERE id = $1",
                    &[&exist_id, &shift_id],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(exist_id)),
                    ("updated".to_string(), Value::Bool(true)),
                ]),
            ))))
        }
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            client
                .execute(
                    "INSERT INTO x_attendance_v2_group_schedule (id, group_id, user_id, schedule_month_string, schedule_date_string, shift_id, creator_person, create_time, update_time) \
                     VALUES ($1,$2,$3,$4,$5,$6,$7,NOW(),NOW())",
                    &[&id, &group_id, &user_id, &month, &date_str, &shift_id, &session.person_unique],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    ("created".to_string(), Value::Bool(true)),
                ]),
            ))))
        }
    }
}

/// GET /attendance/assemble/control/v2/groupschedule/config/group/{groupId}
pub async fn v2_groupschedule_config_get(
    pool: Extension<Pool>,
    Path(group_id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, group_id, config_json, update_time FROM x_attendance_v2_group_schedule_config WHERE group_id = $1 LIMIT 1",
            &[&group_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => Ok(Json(ActionResult::success(Value::Object(
            serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "groupId".to_string(),
                    Value::String(row.get::<_, Option<String>>("group_id").unwrap_or_default()),
                ),
                (
                    "config".to_string(),
                    serde_json::from_str::<Value>(
                        &row.get::<_, Option<String>>("config_json")
                            .unwrap_or_default(),
                    )
                    .unwrap_or(Value::Null),
                ),
                (
                    "updateTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("update_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]),
        )))),
        None => Ok(Json(ActionResult::error("schedule config not found"))),
    }
}

/// GET /attendance/assemble/control/v2/groupschedule/list/group/{groupId}/month/{month}
pub async fn v2_groupschedule_list_group_month(
    pool: Extension<Pool>,
    Path((group_id, month)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, group_id, user_id, schedule_month_string, schedule_date_string, shift_id \
             FROM x_attendance_v2_group_schedule \
             WHERE group_id = $1 AND ($2 = '' OR schedule_month_string = $2 OR SUBSTRING(schedule_date_string, 1, 7) = $2) \
             ORDER BY schedule_date_string ASC, user_id ASC",
            &[&group_id, &month],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "groupId".to_string(),
                    Value::String(row.get::<_, Option<String>>("group_id").unwrap_or_default()),
                ),
                (
                    "userId".to_string(),
                    Value::String(row.get::<_, Option<String>>("user_id").unwrap_or_default()),
                ),
                (
                    "scheduleDateString".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("schedule_date_string")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "shiftId".to_string(),
                    Value::String(row.get::<_, Option<String>>("shift_id").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// POST /attendance/assemble/control/v2/groupschedule/list/filter
pub async fn v2_groupschedule_list_filter(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // 排班按人读：本人 OR 管理员；`userId` 为空时回落会话本人。
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let get = |key: &str| -> String {
        body.as_ref()
            .and_then(|Json(b)| b.get(key))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let group_id = get("groupId");
    let mut user_id = get("userId");
    if user_id.is_empty() {
        user_id = sess.person_unique.clone();
    }
    shared::middleware::require_owner(&pool, &sess, &user_id).await?;
    let month = get("scheduleMonthString");

    let rows = client
        .query(
            "SELECT id, group_id, user_id, schedule_month_string, schedule_date_string, shift_id \
             FROM x_attendance_v2_group_schedule \
             WHERE ($1 = '' OR group_id = $1) AND ($2 = '' OR user_id = $2) \
               AND ($3 = '' OR schedule_month_string = $3) \
             ORDER BY schedule_date_string ASC LIMIT 500",
            &[&group_id, &user_id, &month],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "groupId".to_string(),
                    Value::String(row.get::<_, Option<String>>("group_id").unwrap_or_default()),
                ),
                (
                    "userId".to_string(),
                    Value::String(row.get::<_, Option<String>>("user_id").unwrap_or_default()),
                ),
                (
                    "scheduleMonthString".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("schedule_month_string")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "scheduleDateString".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("schedule_date_string")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "shiftId".to_string(),
                    Value::String(row.get::<_, Option<String>>("shift_id").unwrap_or_default()),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

// ── v2 leave template（1 个） ──────────────────────────────────────

/// GET /attendance/assemble/control/v2/leave/template
pub async fn v2_leave_template() -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "columns".to_string(),
                Value::Array(vec![
                    Value::String("person".to_string()),
                    Value::String("leaveType".to_string()),
                    Value::String("startTime".to_string()),
                    Value::String("endTime".to_string()),
                    Value::String("description".to_string()),
                ]),
            ),
            (
                "fileName".to_string(),
                Value::String("请假导入模板.xlsx".to_string()),
            ),
        ]),
    ))))
}

// ── v2 mobile（3 个） ──────────────────────────────────────────────

fn now_unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 业务「今天」= 北京自然日（UTC+8）。
///
/// `now_unix_secs()` 是 UTC 秒；直接取日期在北京 00:00–08:00 会落到前一天。
/// 考勤日期列（`record_date_string`）是本地日历日，两侧必须同基。
fn business_today_from_unix(secs: u64) -> String {
    date_string_from_unix(secs + 8 * 3600)
}

fn business_today() -> String {
    business_today_from_unix(now_unix_secs())
}

/// GET /attendance/assemble/control/v2/mobile/check/pre
pub async fn v2_mobile_pre_check(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    // 当前用户命中的考勤组（复用 v2_group_person_date 的参与匹配语义）
    let today = business_today();
    let group_rows = client
        .query(
            "SELECT id, group_name, check_type, work_place_id_list \
             FROM x_attendance_v2_group \
             WHERE (',' || COALESCE(participate_list, '') || ',') LIKE ('%,' || $1 || ',%') \
               AND (start_date IS NULL OR start_date = '' OR start_date <= $2) \
               AND (end_date IS NULL OR end_date = '' OR end_date >= $2) \
             ORDER BY create_time DESC LIMIT 1",
            &[&session.person_unique, &today],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let pattern = format!("{}%", today);
    let record_rows = client
        .query(
            "SELECT id, check_in_type, check_in_result, source_type, create_time \
             FROM x_attendance_v2_checkin_record WHERE user_id = $1 AND record_date_string LIKE $2 \
             ORDER BY create_time DESC LIMIT 100",
            &[&session.person_unique, &pattern],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let records: Vec<Value> = record_rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "checkInType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("check_in_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "checkInResult".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("check_in_result")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "sourceType".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("source_type")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let group = group_rows.first().map(|row| {
        Value::Object(serde_json::Map::from_iter([
            ("id".to_string(), Value::String(row.get("id"))),
            (
                "groupName".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("group_name")
                        .unwrap_or_default(),
                ),
            ),
            (
                "checkType".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("check_type")
                        .unwrap_or_default(),
                ),
            ),
            (
                "workPlaceIdList".to_string(),
                Value::String(
                    row.get::<_, Option<String>>("work_place_id_list")
                        .unwrap_or_default(),
                ),
            ),
        ]))
    });
    let can_check_in = group.is_some();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("date".to_string(), Value::String(today)),
            ("group".to_string(), group.unwrap_or(Value::Null)),
            ("canCheckIn".to_string(), Value::Bool(can_check_in)),
            ("records".to_string(), Value::Array(records)),
        ]),
    ))))
}

async fn mobile_check_impl(
    client: &deadpool_postgres::Client,
    pool: &Pool,
    session: &shared::session::Session,
    payload: &Value,
    default_source: &str,
) -> Result<(String, bool), AppError> {
    let user_id = normalize_key(
        payload
            .get("userId")
            .and_then(|v| v.as_str())
            .unwrap_or(&session.person_unique),
    );
    if user_id.is_empty() {
        return Err(AppError::BadRequest("userId is required".to_string()));
    }
    // 与 require_owner 归一化口径保持一致：会话身份同样归一化后再比较，
    // 避免本人（大小写/空白变体）被误判为代他人而强制走 require_owner。
    let session_uid = normalize_key(&session.person_unique);
    if user_id != session_uid {
        shared::middleware::require_owner(pool, session, &user_id).await?;
    }

    let date_str = payload
        .get("recordDateString")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(business_today);

    let check_in_type = json_str(payload, "checkInType");
    if check_in_type.is_empty() {
        return Err(AppError::BadRequest("checkInType is required".to_string()));
    }
    let source_type = payload
        .get("sourceType")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(default_source)
        .to_string();

    let dup = client
        .query_opt(
            "SELECT id FROM x_attendance_v2_checkin_record \
             WHERE user_id = $1 AND record_date_string = $2 AND check_in_type = $3 LIMIT 1",
            &[&user_id, &date_str, &check_in_type],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(row) = dup {
        let exist_id: String = row.get("id");
        return Ok((exist_id, true));
    }

    let id = uuid::Uuid::new_v4().to_string();
    let result = json_opt_str(payload, "checkInResult").unwrap_or_else(|| "Normal".to_string());
    let description = json_opt_str(payload, "description");
    let address = json_opt_str(payload, "recordAddress");
    let longitude = json_opt_str(payload, "longitude");
    let latitude = json_opt_str(payload, "latitude");
    let group_id = json_opt_str(payload, "groupId");
    let shift_id = json_opt_str(payload, "shiftId");

    client
        .execute(
            "INSERT INTO x_attendance_v2_checkin_record (id, user_id, record_date_string, source_type, check_in_result, check_in_type, description, record_address, longitude, latitude, group_id, shift_id, creator_person, create_time, update_time) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,NOW(),NOW())",
            &[&id, &user_id, &date_str, &source_type, &result, &check_in_type, &description, &address, &longitude, &latitude, &group_id, &shift_id, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok((id, false))
}

/// POST /attendance/assemble/control/v2/mobile/check
pub async fn v2_mobile_check(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let (id, duplicated) = mobile_check_impl(&client, &pool, &session, &payload, "移动端").await?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("duplicated".to_string(), Value::Bool(duplicated)),
        ]),
    ))))
}

/// POST /attendance/assemble/control/v2/mobile/check/ from/out
pub async fn v2_mobile_check_from_out(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    // 外部系统调用（门禁等）：允许代他人打卡，但需 admin
    let session_uid = normalize_key(&session.person_unique);
    let target = normalize_key(json_str(&payload, "userId").as_str());
    if !target.is_empty() && target != session_uid {
        require_admin(&pool, &session).await?;
    }
    let (id, duplicated) =
        mobile_check_impl(&client, &pool, &session, &payload, "外部设备").await?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("duplicated".to_string(), Value::Bool(duplicated)),
            ("fromOut".to_string(), Value::Bool(true)),
        ]),
    ))))
}

// ── v2 my（4 个） ──────────────────────────────────────────────────

/// GET /attendance/assemble/control/v2/my/version
pub async fn v2_my_version() -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("version".to_string(), Value::String("2".to_string()))]),
    ))))
}

/// GET /attendance/assemble/control/v2/my/controls
pub async fn v2_my_controls(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;

    // 是否考勤组协助管理员：assist_admin_list 含本人
    let client = shared::db::acquire(&pool).await?;
    let assist_rows = client
        .query(
            "SELECT 1 FROM x_attendance_v2_group \
             WHERE (',' || COALESCE(assist_admin_list, '') || ',') LIKE ('%,' || $1 || ',%') LIMIT 1",
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("admin".to_string(), Value::Bool(admin)),
            ("readAdmin".to_string(), Value::Bool(admin)),
            (
                "assistAdmin".to_string(),
                Value::Bool(!assist_rows.is_empty()),
            ),
        ]),
    ))))
}

/// POST /attendance/assemble/control/v2/my/detail/list
pub async fn v2_my_detail_list(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let date = body
        .as_ref()
        .map(|Json(b)| {
            b.get("date")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string()
        })
        .unwrap_or_default();

    let rows = if date.is_empty() {
        client
            .query(
                "SELECT id, person_id, date, status, create_time FROM x_attendance_detail \
                 WHERE person_id = $1 ORDER BY date DESC LIMIT 100",
                &[&session.person_unique],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    } else {
        client
            .query(
                "SELECT id, person_id, date, status, create_time FROM x_attendance_detail \
                 WHERE person_id = $1 AND date = $2 ORDER BY date DESC LIMIT 100",
                &[&session.person_unique, &date],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    };

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                (
                    "id".to_string(),
                    Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
                ),
                (
                    "personId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("person_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "date".to_string(),
                    Value::String(row.get::<_, Option<String>>("date").unwrap_or_default()),
                ),
                (
                    "status".to_string(),
                    Value::String(row.get::<_, Option<String>>("status").unwrap_or_default()),
                ),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]))
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// POST /attendance/assemble/control/v2/my/rest/date/check
pub async fn v2_my_rest_date_check(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t109：配置类读端（workday 配置无 person 归属列），只补会话门；门放在参数校验之前。
    let _session = require_session(session)?;
    let date = body
        .as_ref()
        .map(|Json(b)| {
            b.get("date")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string()
        })
        .unwrap_or_default();
    if date.len() != 10 {
        return Err(AppError::BadRequest(
            "date(yyyy-MM-dd) is required".to_string(),
        ));
    }

    let client = shared::db::acquire(&pool).await?;

    // workday 配置表：命中记录按 is_workday 判定；未配置默认视为工作日
    let row = client
        .query_opt(
            "SELECT is_workday FROM x_attendance_workday_config WHERE work_date = $1 ORDER BY create_time DESC LIMIT 1",
            &[&date],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let is_rest = match row {
        Some(row) => !row.get::<_, Option<bool>>("is_workday").unwrap_or(true),
        None => false,
    };

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("date".to_string(), Value::String(date)),
            ("restDay".to_string(), Value::Bool(is_rest)),
        ]),
    ))))
}

// ── v2 record（4 个） ──────────────────────────────────────────────

/// GET /attendance/assemble/control/v2/record/delete/people/{people}/date/{date}
pub async fn v2_record_delete_people_date(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path((people, date)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let people = normalize_key(&people);
    let date = date.trim();
    if people.is_empty() || date.len() != 10 {
        return Err(AppError::BadRequest(
            "people and date(yyyy-MM-dd) are required".to_string(),
        ));
    }

    // 仅本人或管理员可删除打卡记录（IDOR）
    shared::middleware::require_owner(&pool, &session, &people).await?;

    let mut client = shared::db::acquire(&pool).await?;
    let pattern = format!("{}%", date);

    // 同一人同一天的两表打卡记录逻辑上是同一实体，双删必须原子防半删态。
    let tx = client.transaction().await?;
    let n_record = tx
        .execute(
            "DELETE FROM x_attendance_record WHERE user_id = $1 AND check_in_time LIKE $2",
            &[&people, &pattern],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let n_checkin = tx
        .execute(
            "DELETE FROM x_attendance_v2_checkin_record WHERE user_id = $1 AND record_date_string = $2",
            &[&people, &date],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    tx.commit().await?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "recordDeleted".to_string(),
                Value::Number(serde_json::Number::from(n_record as i64)),
            ),
            (
                "checkinDeleted".to_string(),
                Value::Number(serde_json::Number::from(n_checkin as i64)),
            ),
        ]),
    ))))
}

/// GET /attendance/assemble/control/v2/record/template
pub async fn v2_record_template() -> Result<Json<ActionResult<Value>>, AppError> {
    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "columns".to_string(),
                Value::Array(vec![
                    Value::String("userId".to_string()),
                    Value::String("recordDateString".to_string()),
                    Value::String("checkInType".to_string()),
                    Value::String("checkInResult".to_string()),
                    Value::String("description".to_string()),
                ]),
            ),
            (
                "fileName".to_string(),
                Value::String("打卡记录导入模板.xlsx".to_string()),
            ),
        ]),
    ))))
}

async fn import_checkin_rows(
    pool: &Pool,
    session: &shared::session::Session,
    rows: &[Value],
    default_source: &str,
) -> Result<(i64, Vec<String>), AppError> {
    let admin = shared::middleware::is_admin(pool, &session.person_unique).await;
    let mut client = shared::db::acquire(pool).await?;
    // 整批导入包同一事务：中途失败不得留下部分行已导入的半导入态。
    let tx = client.transaction().await?;
    let mut inserted: i64 = 0;
    let mut ids: Vec<String> = Vec::with_capacity(rows.len());

    // 两段式：先全量校验+解析（任一行非法即整批 Err→事务回滚，不留半导入态），
    // 再一条预取去重 + 一条 UNNEST 批量 INSERT——取代原「逐行 query_opt 查重 + 逐行
    // INSERT」的事务内最多 2N 次往返。
    struct Parsed {
        user_id: String,
        date_str: String,
        check_in_type: String,
        source_type: String,
        result: String,
        description: Option<String>,
    }
    let mut parsed: Vec<Parsed> = Vec::with_capacity(rows.len());
    for item in rows {
        let user_id = normalize_key(item.get("userId").and_then(|v| v.as_str()).unwrap_or(""));
        if user_id.is_empty() {
            return Err(AppError::BadRequest("each row requires userId".to_string()));
        }
        // 与 import 者会话身份归一化后比较：本人（大小写/空白变体）导入自己的行应放行，
        // 代他人导入仍须 admin，避免归一化输入与原始会话口径不一致导致的误拒/误判。
        let session_uid = normalize_key(&session.person_unique);
        if !admin && user_id != session_uid {
            return Err(AppError::Forbidden);
        }
        let date_str = item
            .get("recordDateString")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.trim().to_string())
            .unwrap_or_else(business_today);
        let check_in_type = item
            .get("checkInType")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if check_in_type.is_empty() {
            return Err(AppError::BadRequest(
                "each row requires checkInType".to_string(),
            ));
        }
        let source_type = item
            .get("sourceType")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(default_source)
            .to_string();
        let result = item
            .get("checkInResult")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Normal")
            .to_string();
        let description = item
            .get("description")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        parsed.push(Parsed {
            user_id,
            date_str,
            check_in_type,
            source_type,
            result,
            description,
        });
    }

    // __R23_PREFETCH__
    // 预取既有去重键：三列各自 ANY（会过取笛卡尔候选），按精确三元组建图后仅查本批
    // 真实键，过取项永不被命中故无害；首行胜等价原 LIMIT 1。
    use std::collections::HashMap;
    let u_all: Vec<&str> = parsed.iter().map(|p| p.user_id.as_str()).collect();
    let d_all: Vec<&str> = parsed.iter().map(|p| p.date_str.as_str()).collect();
    let t_all: Vec<&str> = parsed.iter().map(|p| p.check_in_type.as_str()).collect();
    let existing = tx
        .query(
            "SELECT id, user_id, record_date_string, check_in_type FROM x_attendance_v2_checkin_record \
             WHERE user_id = ANY($1) AND record_date_string = ANY($2) AND check_in_type = ANY($3)",
            &[&u_all, &d_all, &t_all],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut by_key: HashMap<(String, String, String), String> = HashMap::new();
    for row in &existing {
        let key = (
            row.get::<_, String>("user_id"),
            row.get::<_, String>("record_date_string"),
            row.get::<_, String>("check_in_type"),
        );
        by_key
            .entry(key)
            .or_insert_with(|| row.get::<_, String>("id"));
    }

    // 第二遍按行序定 id：命中既有或本批先行同键则复用（本批内去重靠边插边建图，
    // 等价原事务内自见写入），否则新 uuid 入批。
    let mut ins_id: Vec<String> = Vec::new();
    let mut ins_user: Vec<String> = Vec::new();
    let mut ins_date: Vec<String> = Vec::new();
    let mut ins_source: Vec<String> = Vec::new();
    let mut ins_result: Vec<String> = Vec::new();
    let mut ins_type: Vec<String> = Vec::new();
    let mut ins_desc: Vec<Option<String>> = Vec::new();
    for p in &parsed {
        let key = (
            p.user_id.clone(),
            p.date_str.clone(),
            p.check_in_type.clone(),
        );
        if let Some(existing_id) = by_key.get(&key) {
            ids.push(existing_id.clone());
            continue;
        }
        let id = uuid::Uuid::new_v4().to_string();
        by_key.insert(key, id.clone());
        ids.push(id.clone());
        ins_id.push(id);
        ins_user.push(p.user_id.clone());
        ins_date.push(p.date_str.clone());
        ins_source.push(p.source_type.clone());
        ins_result.push(p.result.clone());
        ins_type.push(p.check_in_type.clone());
        ins_desc.push(p.description.clone());
    }

    if !ins_id.is_empty() {
        tx.execute(
            "INSERT INTO x_attendance_v2_checkin_record \
             (id, user_id, record_date_string, source_type, check_in_result, check_in_type, description, creator_person, create_time, update_time) \
             SELECT t.id, t.user_id, t.record_date_string, t.source_type, t.check_in_result, t.check_in_type, t.description, $8, NOW(), NOW() \
             FROM UNNEST($1::text[], $2::text[], $3::text[], $4::text[], $5::text[], $6::text[], $7::text[]) \
                  AS t(id, user_id, record_date_string, source_type, check_in_result, check_in_type, description)",
            &[&ins_id, &ins_user, &ins_date, &ins_source, &ins_result, &ins_type, &ins_desc, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
        inserted = ins_id.len() as i64;
    }

    tx.commit().await?;
    Ok((inserted, ids))
}

/// POST /attendance/assemble/control/v2/record/import
pub async fn v2_record_import(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let rows = payload
        .get("rows")
        .and_then(|v| v.as_array())
        .ok_or_else(|| AppError::BadRequest("rows array is required".to_string()))?;
    if rows.is_empty() {
        return Err(AppError::BadRequest("rows must not be empty".to_string()));
    }

    let (inserted, ids) = import_checkin_rows(&pool, &session, rows, "导入").await?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "inserted".to_string(),
                Value::Number(serde_json::Number::from(inserted)),
            ),
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(ids.len() as i64)),
            ),
            (
                "ids".to_string(),
                Value::Array(ids.into_iter().map(Value::String).collect()),
            ),
        ]),
    ))))
}

/// POST /attendance/assemble/control/v2/record/import/daily
pub async fn v2_record_import_daily(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let date_str = payload
        .get("date")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if date_str.len() != 10 {
        return Err(AppError::BadRequest(
            "date(yyyy-MM-dd) is required".to_string(),
        ));
    }
    let records = payload
        .get("records")
        .and_then(|v| v.as_array())
        .ok_or_else(|| AppError::BadRequest("records array is required".to_string()))?;
    if records.is_empty() {
        return Err(AppError::BadRequest(
            "records must not be empty".to_string(),
        ));
    }

    // 归一化：为每行补齐 recordDateString 后复用批量导入
    let normalized: Vec<Value> = records
        .iter()
        .map(|r| {
            let mut obj = r.clone();
            if let Some(map) = obj.as_object_mut() {
                map.entry("recordDateString".to_string())
                    .or_insert_with(|| Value::String(date_str.clone()));
            }
            obj
        })
        .collect();

    let (inserted, ids) = import_checkin_rows(&pool, &session, &normalized, "导入").await?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("date".to_string(), Value::String(date_str)),
            (
                "inserted".to_string(),
                Value::Number(serde_json::Number::from(inserted)),
            ),
            (
                "ids".to_string(),
                Value::Array(ids.into_iter().map(Value::String).collect()),
            ),
        ]),
    ))))
}

// ── v2 workplace（4 个，复用 x_attendance_workplace 表） ───────────

/// POST /attendance/assemble/control/v2/workplace
pub async fn v2_workplace_post(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_admin(&pool, &session).await?;

    let name = json_str(&payload, "name");
    if name.trim().is_empty() {
        return Err(AppError::BadRequest("name is required".to_string()));
    }
    let address = json_opt_str(&payload, "address");
    let req_id = json_opt_str(&payload, "id");

    let client = shared::db::acquire(&pool).await?;

    // 归一化查重：同名（trim+lower）地点只保留一行；带 id 则按 id 更新
    let target_id: Option<String> = match req_id {
        Some(ref id) => {
            let exists = client
                .query_opt("SELECT id FROM x_attendance_workplace WHERE id = $1", &[id])
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            exists.map(|row| row.get::<_, Option<String>>("id").unwrap_or_default())
        }
        None => {
            let norm = normalize_key(&name);
            client
                .query_opt(
                    "SELECT id FROM x_attendance_workplace WHERE LOWER(TRIM(name)) = $1 LIMIT 1",
                    &[&norm],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
                .map(|row| row.get::<_, Option<String>>("id").unwrap_or_default())
        }
    };

    match target_id {
        Some(id) if !id.is_empty() => {
            client
                .execute(
                    "UPDATE x_attendance_workplace SET name = $2, address = $3, update_person = $4, update_time = NOW() WHERE id = $1",
                    &[&id, &name, &address, &session.person_unique],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    ("name".to_string(), Value::String(name)),
                    ("updated".to_string(), Value::Bool(true)),
                ]),
            ))))
        }
        _ => {
            let id = uuid::Uuid::new_v4().to_string();
            client
                .execute(
                    "INSERT INTO x_attendance_workplace (id, name, address, creator, creator_person, update_person, create_time, update_time) \
                     VALUES ($1,$2,$3,$4,$4,$4,NOW(),NOW())",
                    &[&id, &name, &address, &session.person_unique],
                )
                .await
                .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
            Ok(Json(ActionResult::success(Value::Object(
                serde_json::Map::from_iter([
                    ("id".to_string(), Value::String(id)),
                    ("name".to_string(), Value::String(name)),
                    ("created".to_string(), Value::Bool(true)),
                ]),
            ))))
        }
    }
}

/// DELETE /attendance/assemble/control/v2/workplace/{id}
pub async fn v2_workplace_delete(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    delete_admin_record(&pool, "x_attendance_workplace", &id, &session, "workplace").await
}

/// GET /attendance/assemble/control/v2/workplace/list/all
pub async fn v2_workplace_list_all(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, address, create_time FROM x_attendance_workplace ORDER BY create_time DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(workplace_row_value).collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

fn workplace_row_value(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    Value::Object(serde_json::Map::from_iter([
        (
            "id".to_string(),
            Value::String(row.get::<_, Option<String>>("id").unwrap_or_default()),
        ),
        (
            "name".to_string(),
            Value::String(row.get::<_, Option<String>>("name").unwrap_or_default()),
        ),
        (
            "address".to_string(),
            Value::String(row.get::<_, Option<String>>("address").unwrap_or_default()),
        ),
        (
            "createTime".to_string(),
            Value::String(
                row.get::<_, Option<String>>("create_time")
                    .unwrap_or_default(),
            ),
        ),
    ]))
}

/// POST /attendance/assemble/control/v2/workplace/list/ids
pub async fn v2_workplace_list_ids(
    pool: Extension<Pool>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    const MAX_BATCH_IDS: usize = 200;
    let ids = payload
        .get("ids")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    // 批量上限：超大 id 列表会拖垮 string_to_array + ANY 查询（资源保护）。
    if ids.len() > MAX_BATCH_IDS {
        return Err(AppError::BadRequest(format!(
            "batch size {} exceeds limit {MAX_BATCH_IDS}",
            ids.len()
        )));
    }
    let ids = ids.join(",");
    if ids.is_empty() {
        return Err(AppError::BadRequest("ids array is required".to_string()));
    }

    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, address, create_time FROM x_attendance_workplace \
             WHERE id = ANY(string_to_array($1, ',')) ORDER BY create_time DESC",
            &[&ids],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows.iter().map(workplace_row_value).collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

#[cfg(test)]
mod business_day_tests {
    use super::{business_today_from_unix, date_string_from_unix};

    /// 固定时刻，任何真实钟点跑都断言同一件事。
    #[test]
    fn business_day_is_beijing_natural_day_in_early_window() {
        // UTC 2026-11-04T16:30Z = 北京 11-05 00:30（早窗）
        let early = 1_793_809_800u64;
        assert_eq!(
            date_string_from_unix(early),
            "2026-11-04",
            "UTC 截日仍是 11-04（旧实现取这个值）"
        );
        assert_eq!(
            business_today_from_unix(early),
            "2026-11-05",
            "业务日必须是北京自然日 11-05"
        );
        // 北京 11-04 23:59:59 → 仍是 11-04
        assert_eq!(business_today_from_unix(1_793_807_999), "2026-11-04");
        // 北京 11-05 08:00（早窗出口）→ 11-05
        assert_eq!(business_today_from_unix(1_793_836_800), "2026-11-05");
    }
}
