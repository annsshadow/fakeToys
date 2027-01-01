// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! plan002 U2 — calendar_assemble_control 端点闭合（对照 x_calendar_assemble_control
//! 契约全集 31 条，第 1 批 7 条见下文，本文件补齐剩余 24 条）。
//!
//! 分层约定（沿用 bbs/cms U2 先例）：
//! - 读操作公开（list/public、{id} 详情、setting 列表、follow 查询）；
//! - 个人资源（list/my、follow、manager）需要会话；管理判定走 shared::middleware::is_admin；
//! - 写/删操作做 IDOR 门禁：仅资源属主或管理员可操作；
//! - 全部走真实参数化 SQL，复用既有 cal_calendar / cal_event / cal_setting 等表，
//!   关注关系、留言、事件重复分组由 migrations/085_calendar_mind_u2_columns.sql 补齐。

use axum::{
    Json,
    extract::{Extension, Path},
};
use chrono::{DateTime, NaiveDate, NaiveDateTime};
use deadpool_postgres::Pool;
use serde_json::{Value, json};
use shared::{error::AppError, response::ActionResult};

type ApiResult = Result<Json<ActionResult<Value>>, AppError>;

/// 事件列表单次请求允许的最大页长（与 `CALENDAR_EVENT_PAGE_MAX` 同口径）。
/// 缺省页长与上限统一取 `shared::calendar_access::CALENDAR_EVENT_PAGE_MAX`
///（`calendar` crate 的 `CALENDAR_EVENT_PAGE_MAX` 是同一常量的 re-export）。
const EVENT_FILTER_PAGE_SIZE: i64 = shared::calendar_access::CALENDAR_EVENT_PAGE_MAX;

/// 将应用层时间字符串转换为 RFC2445 DATE-TIME 基本格式（#767）。
/// 支持 `YYYY-MM-DD[ T]HH:MM[:SS]`、RFC3339 UTC/偏移与纯日期；
/// 无法识别的自由格式退化为原值，避免正常事件导出丢 DTSTART/DTEND。
pub(crate) fn to_ical_datetime(raw: Option<&str>) -> String {
    let s = raw.unwrap_or("").trim();
    if s.is_empty() {
        return String::new();
    }
    if s.len() == 10 {
        if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
            return d.format("%Y%m%d").to_string();
        }
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return dt
            .with_timezone(&chrono::Utc)
            .format("%Y%m%dT%H%M%SZ")
            .to_string();
    }
    let norm = s.replacen(' ', "T", 1);
    for fmt in ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M"] {
        if let Ok(ndt) = NaiveDateTime::parse_from_str(&norm, fmt) {
            return ndt.format("%Y%m%dT%H%M%S").to_string();
        }
    }
    s.to_string()
}

/// 结束时间不得早于开始时间（#588，与控制面/event_create 同口径，允许相等）。
pub(crate) fn validate_event_time_range(
    start: Option<&str>,
    end: Option<&str>,
) -> Result<(), AppError> {
    fn parse_naive(s: &str) -> Option<NaiveDateTime> {
        let norm = s.trim().replacen(' ', "T", 1);
        NaiveDateTime::parse_from_str(&norm, "%Y-%m-%dT%H:%M:%S")
            .or_else(|_| NaiveDateTime::parse_from_str(&norm, "%Y-%m-%dT%H:%M"))
            .or_else(|_| {
                NaiveDate::parse_from_str(&norm, "%Y-%m-%d")
                    .ok()
                    .and_then(|d| d.and_hms_opt(0, 0, 0))
                    .ok_or(())
            })
            .ok()
    }
    let (Some(s), Some(e)) = (start.map(str::trim), end.map(str::trim)) else {
        return Ok(());
    };
    if s.is_empty() || e.is_empty() {
        return Ok(());
    }
    if let (Ok(sa), Ok(ea)) = (
        DateTime::parse_from_rfc3339(s),
        DateTime::parse_from_rfc3339(e),
    ) {
        if ea < sa {
            return Err(AppError::BadRequest("end-before-start".to_string()));
        }
        return Ok(());
    }
    if let (Some(sn), Some(en)) = (parse_naive(s), parse_naive(e)) {
        if en < sn {
            return Err(AppError::BadRequest("end-before-start".to_string()));
        }
    }
    Ok(())
}

/// 安全审计（round4-b70）：setting_create 真写收"会话存在档"门禁。
/// 无会话（Option<Extension<Session>> = None）→ 401，门置于首个 DB 访问
/// （`pool.get()`）之前，杜绝匿名写 `cal_setting`。
pub(crate) fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

fn calendar_row_to_value(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    let mut map = serde_json::Map::new();
    map.insert("id".into(), Value::String(row.get("id")));
    map.insert("name".into(), Value::String(row.get("name")));
    map.insert("type".into(), Value::String(row.get("type")));
    map.insert(
        "target".into(),
        row.get::<_, Option<String>>("target")
            .map(Value::String)
            .unwrap_or(Value::Null),
    );
    map.insert(
        "color".into(),
        row.get::<_, Option<String>>("color")
            .map(Value::String)
            .unwrap_or(Value::Null),
    );
    map.insert(
        "description".into(),
        row.get::<_, Option<String>>("description")
            .map(Value::String)
            .unwrap_or(Value::Null),
    );
    map.insert("createor".into(), Value::String(row.get("createor")));
    map.insert("isPublic".into(), Value::Bool(row.get("is_public")));
    map.insert("status".into(), Value::String(row.get("status")));
    Value::Object(map)
}

fn event_row_to_value(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    json!({
        "id": row.get::<_, String>("id"),
        "calendarId": row.get::<_, Option<String>>("calendar_id").unwrap_or_default(),
        "title": row.get::<_, Option<String>>("title").unwrap_or_default(),
        "content": row.get::<_, Option<String>>("content"),
        "location": row.get::<_, Option<String>>("location"),
        "startTime": row.get::<_, Option<String>>("start_time"),
        "endTime": row.get::<_, Option<String>>("end_time"),
        "allDay": row.get::<_, bool>("all_day"),
        "visibility": row.get::<_, Option<String>>("visibility").unwrap_or_default(),
        "status": row.get::<_, Option<String>>("status").unwrap_or_default(),
        "createor": row.get::<_, Option<String>>("createor").unwrap_or_default(),
    })
}

async fn require_person_is_manager(pool: &Pool, person_unique: &str) -> Result<bool, AppError> {
    Ok(shared::middleware::is_admin(pool, person_unique).await)
}

/// 校验请求人是否为日历属主或管理员（IDOR 门禁）。
async fn person_can_manage_calendar(
    pool: &Pool,
    person: &str,
    calendar_id: &str,
) -> Result<bool, AppError> {
    if require_person_is_manager(pool, person).await? {
        return Ok(true);
    }
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT createor FROM cal_calendar WHERE id = $1",
            &[&calendar_id.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(match row {
        Some(r) => {
            let owner: Option<String> = r.get("createor");
            owner.map(|v| v == person).unwrap_or(false)
        }
        None => false,
    })
}

/// 校验请求人是否为事件属主或管理员（IDOR 门禁）。
async fn person_can_manage_event(
    pool: &Pool,
    person: &str,
    event_id: &str,
) -> Result<bool, AppError> {
    if require_person_is_manager(pool, person).await? {
        return Ok(true);
    }
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT createor FROM cal_event WHERE id = $1",
            &[&event_id.to_string()],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(match row {
        Some(r) => {
            let owner: Option<String> = r.get("createor");
            owner.map(|v| v == person).unwrap_or(false)
        }
        None => false,
    })
}

/// 事件读归属谓词：本人 OR 管理员；`cal_calendar.is_public=true` 视为已公开。
/// 归属链 `cal_event.calendar_id -> cal_calendar.id` 直接进主查询 WHERE，
/// 先授权后取数；取不到行统一 403，不区分「不存在」与「无权」。
fn event_read_predicate(actor_ph: &str) -> String {
    format!(
        "((c.is_public = TRUE \
          OR NULLIF(BTRIM(e.createor), '') = {actor_ph} \
          OR NULLIF(BTRIM(c.createor), '') = {actor_ph} \
          OR EXISTS(\
              SELECT 1 FROM auth_person p \
                JOIN auth_person_role pr ON pr.person_id = p.id \
                JOIN auth_role r ON r.id = pr.role_id \
               WHERE {} \
                 AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false)) \
         AND (COALESCE(e.visibility, 'PUBLIC') <> 'PRIVATE' \
              OR NULLIF(BTRIM(e.createor), '') = {actor_ph} \
              OR EXISTS(\
                  SELECT 1 FROM auth_person p \
                    JOIN auth_person_role pr ON pr.person_id = p.id \
                    JOIN auth_role r ON r.id = pr.role_id \
                   WHERE {} \
                     AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false)))",
        shared::identity::caller_id_is("p", actor_ph),
        shared::identity::caller_id_is("p", actor_ph)
    )
}

/// O9：日历读面门禁——公开日历全员可读；私有仅属主/管理员。
async fn person_can_read_calendar(
    pool: &Pool,
    person: &str,
    calendar_id: &str,
    is_public: bool,
) -> Result<bool, AppError> {
    if is_public {
        return Ok(true);
    }
    person_can_manage_calendar(pool, person, calendar_id).await
}

// ═══════════════════════════ 第 1 批（既有 7 条）═════════════════════════

/// GET /calendar_assemble_control/calendar/list/my —— 我能访问的日历（个人域）
#[allow(non_snake_case)]
pub async fn calendar_list_my(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, type, target, color, description, createor, is_public, status \
             FROM cal_calendar \
             WHERE status = 'OPEN' AND (createor = $1 OR target = $1) \
             ORDER BY create_time DESC",
            &[&session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let mut my_calendars = Vec::new();
    let mut unit_calendars = Vec::new();
    for r in rows.iter() {
        let v = calendar_row_to_value(r);
        let is_unit = r
            .get::<_, Option<String>>("type")
            .unwrap_or_default()
            .eq_ignore_ascii_case("UNIT");
        if is_unit {
            unit_calendars.push(v);
        } else {
            my_calendars.push(v);
        }
    }

    Ok(Json(ActionResult::success(json!({
        "myCalendars": my_calendars,
        "unitCalendars": unit_calendars,
    }))))
}

/// GET /calendar_assemble_control/calendar/list/public —— 所有公开日历
#[allow(non_snake_case)]
pub async fn calendar_list_public(pool: Extension<Pool>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, type, target, color, description, createor, is_public, status \
             FROM cal_calendar WHERE status = 'OPEN' AND is_public = true \
             ORDER BY create_time DESC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let items: Vec<Value> = rows.iter().map(calendar_row_to_value).collect();
    let total_items = items.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(items),
        total_items as i64,
        0,
    )))
}

/// GET /calendar_assemble_control/calendar/{id} —— 按 ID 获取日历信息
#[allow(non_snake_case)]
pub async fn calendar_get(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, type, target, color, description, createor, is_public, status \
             FROM cal_calendar WHERE id = $1 AND status = 'OPEN'",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(r) => {
            // O9：私有日历仅属主/管理员可读（原无校验，矩阵 canary 实证泄露）
            let is_public: bool = r.get::<_, Option<bool>>("is_public").unwrap_or(false);
            if !person_can_read_calendar(&pool, &session.person_unique, &id, is_public).await? {
                return Err(AppError::Forbidden);
            }
            Ok(Json(ActionResult::success(calendar_row_to_value(&r))))
        }
        None => Ok(Json(ActionResult::error("calendar not found"))),
    }
}

/// GET /calendar_assemble_control/calendar/ismanager —— 当前用户是否管理员
#[allow(non_snake_case)]
pub async fn calendar_ismanager(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> ApiResult {
    let is_manager = require_person_is_manager(&pool, &session.person_unique).await?;
    Ok(Json(ActionResult::success(json!({ "value": is_manager }))))
}

/// GET /calendar_assemble_control/event/{id} —— 按 ID 获取日程事件
#[allow(non_snake_case)]
pub async fn event_get(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let sql = format!(
        "SELECT e.id, e.calendar_id, e.title, e.content, e.location, e.start_time, e.end_time, \
         e.all_day, e.visibility, e.status, e.createor \
         FROM cal_event e LEFT JOIN cal_calendar c ON c.id = e.calendar_id \
         WHERE e.id = $1 AND e.status = 'OPEN' AND {}",
        event_read_predicate("$2")
    );
    let row = client
        .query_opt(&sql, &[&id, &session.person_unique])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(r) => Ok(Json(ActionResult::success(event_row_to_value(&r)))),
        None => Err(AppError::Forbidden),
    }
}

/// GET /calendar_assemble_control/setting/list/all —— 日历设置列表
#[allow(non_snake_case)]
pub async fn setting_list_all(pool: Extension<Pool>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, code, name, description, value, order_no, person \
             FROM cal_setting ORDER BY order_no ASC",
            &[],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let items: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<_, String>("id"),
                "code": r.get::<_, String>("code"),
                "name": r.get::<_, Option<String>>("name").unwrap_or_default(),
                "description": r.get::<_, Option<String>>("description").unwrap_or_default(),
                "value": r.get::<_, Option<String>>("value").unwrap_or_default(),
                "order": r.get::<_, i32>("order_no"),
                "person": r.get::<_, Option<String>>("person").unwrap_or_default(),
            })
        })
        .collect();
    let total_items = items.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(items),
        total_items as i64,
        0,
    )))
}

/// GET /calendar_assemble_control/setting/ismanager —— 当前用户是否设置管理员
#[allow(non_snake_case)]
pub async fn setting_ismanager(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
) -> ApiResult {
    let is_manager = require_person_is_manager(&pool, &session.person_unique).await?;
    Ok(Json(ActionResult::success(json!({ "value": is_manager }))))
}

// ═══════════════════════════ 第 2 批（补齐 24 条）═════════════════════════

/// POST /calendar_assemble_control/calendar —— 创建日历
#[allow(non_snake_case)]
pub async fn calendar_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> ApiResult {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let cal_type = body
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("PERSONAL")
        .to_string();
    // #579: 与 calendar::calendar_create 对齐缺省值，避免 NULL target/color。
    let target = body
        .get("target")
        .and_then(|v| v.as_str())
        .unwrap_or("person")
        .to_string();
    let color = body
        .get("color")
        .and_then(|v| v.as_str())
        .unwrap_or("#1462be")
        .to_string();
    let description = body
        .get("description")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let is_public = body
        .get("isPublic")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let person = sess.person_unique.clone();

    client
        .execute(
            "INSERT INTO cal_calendar (id, name, type, is_public, status, target, color, \
             description, createor, create_time) \
             VALUES ($1, $2, $3, $4, 'OPEN', $5, $6, $7, $8, NOW())",
            &[
                &id,
                &name,
                &cal_type,
                &is_public,
                &target,
                &color,
                &description,
                &person,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(json!({
        "id": id,
        "name": name,
        "type": cal_type,
        "isPublic": is_public,
        "createor": person,
    }))))
}

/// GET /calendar_assemble_control/calendar/follow/{id} —— 当前用户是否关注该日历
#[allow(non_snake_case)]
pub async fn calendar_follow_get(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let count: i64 = client
        .query_one(
            "SELECT COUNT(*) AS c FROM cal_calendar_follow WHERE calendar_id = $1 AND person = $2",
            &[&id, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get("c");
    // W12 收敛：对齐 ActionFollowCalendar 契约——Wo extends WrapOutBoolean（仅 value 键）
    Ok(Json(ActionResult::success(json!({ "value": count > 0 }))))
}

/// GET /calendar_assemble_control/calendar/follow/{id}/cancel —— 取消关注
#[allow(non_snake_case)]
pub async fn calendar_follow_cancel(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "DELETE FROM cal_calendar_follow WHERE calendar_id = $1 AND person = $2",
            &[&id, &session.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    // W12 收敛：对齐 ActionFollowCalendarCancel 契约——WrapOutBoolean（仅 value 键）
    Ok(Json(ActionResult::success(json!({ "value": n > 0 }))))
}

/// GET /calendar_assemble_control/calendar/ismanager/calendar/{id} —— 当前用户是否某日历管理员
#[allow(non_snake_case)]
pub async fn calendar_ismanager_calendar(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    let allowed = person_can_manage_calendar(&pool, &session.person_unique, &id).await?;
    Ok(Json(ActionResult::success(json!({ "value": allowed }))))
}

/// PUT /calendar_assemble_control/calendar/list/filter —— 按条件过滤日历
#[allow(non_snake_case)]
pub async fn calendar_list_filter(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    // LIKE 模式绑定值转义，防 % _ 通配注入
    let name: Option<String> = body
        .get("name")
        .and_then(|v| v.as_str())
        .map(shared::db::escape_like);
    let cal_type: Option<String> = body
        .get("type")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    // O9：非管理员仅见公开日历+本人日历（原全局遍历可枚举他人私有日历名）
    let is_manager = require_person_is_manager(&pool, &session.person_unique).await?;
    let scope = if is_manager {
        ""
    } else {
        " AND (is_public = true OR createor = $3)"
    };
    let sql = format!(
        "SELECT id, name, type, target, color, description, createor, is_public, status \
         FROM cal_calendar \
         WHERE status = 'OPEN' \
           AND ($1::text IS NULL OR name ILIKE '%' || $1 || '%') \
           AND ($2::text IS NULL OR type = $2){scope} \
         ORDER BY create_time DESC LIMIT 200"
    );
    let rows = if is_manager {
        client.query(&sql, &[&name, &cal_type]).await
    } else {
        client
            .query(&sql, &[&name, &cal_type, &session.person_unique])
            .await
    }
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let items: Vec<Value> = rows.iter().map(calendar_row_to_value).collect();
    let total_items = items.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(items),
        total_items as i64,
        0,
    )))
}

/// GET /calendar_assemble_control/calendar/manager/list/with/person/{id} —— 含某人的日历管理员列表
#[allow(non_snake_case)]
pub async fn calendar_manager_list_with_person(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    // O9：日历管理员名单属管理面信息——仅该日历属主/管理员可见
    // （原无校验，任何登录用户可探私有日历名与属主，矩阵 canary 实证）
    if !person_can_manage_calendar(&pool, &session.person_unique, &id).await? {
        return Err(AppError::Forbidden);
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, createor, creator_person FROM cal_calendar WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let managers: Vec<Value> = match row {
        Some(r) => vec![json!({
            "calendarId": r.get::<_, Option<String>>("id").unwrap_or_default(),
            "calendarName": r.get::<_, Option<String>>("name").unwrap_or_default(),
            "person": r.get::<_, Option<String>>("createor").unwrap_or_default(),
            "creatorPerson": r.get::<_, Option<String>>("creator_person").unwrap_or_default(),
        })],
        None => vec![],
    };
    let total_managers = managers.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(managers),
        total_managers as i64,
        0,
    )))
}

/// DELETE /calendar_assemble_control/calendar/{id} —— 删除日历（IDOR 门禁）
#[allow(non_snake_case)]
pub async fn calendar_delete(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> ApiResult {
    let sess = require_session(session)?;
    if !person_can_manage_calendar(&pool, &sess.person_unique, &id).await? {
        return Ok(Json(ActionResult::error(
            "forbidden: not calendar owner or admin",
        )));
    }
    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute("DELETE FROM cal_calendar WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("calendar not found")));
    }
    Ok(Json(ActionResult::success(json!({ "deleted": n }))))
}

/// POST /calendar_assemble_control/event —— 创建事件
#[allow(non_snake_case)]
pub async fn event_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> ApiResult {
    let sess = require_session(session)?;
    let id = uuid::Uuid::new_v4().to_string();
    let calendar_id = body
        .get("calendarId")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    // 归属门：事件只能落在本人可管理的日历内（本人或管理员）。读侧
    // `EVENT_READ_PREDICATE` / `event_list_filter` 以 `cal_calendar.createor`
    // 判归属，未校验 calendarId 时可向他人日历注入事件并被属主读到。
    if let Some(cal) = calendar_id.as_deref().filter(|s| !s.is_empty()) {
        if !person_can_manage_calendar(&pool, &sess.person_unique, cal).await? {
            return Err(AppError::Forbidden);
        }
    }
    let client = shared::db::acquire(&pool).await?;
    let title = body
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let content = body
        .get("content")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let location = body
        .get("location")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let start_time = body
        .get("startTime")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let end_time = body
        .get("endTime")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let all_day = body
        .get("allDay")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    // #580: 缺省 visibility 统一为 PUBLIC，历史 NULL 由读取侧兼容。
    let visibility = shared::calendar_access::normalize_visibility(
        body.get("visibility").and_then(|v| v.as_str()),
    )?;
    validate_event_time_range(start_time.as_deref(), end_time.as_deref())?;
    let master_id = body
        .get("masterId")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let person = sess.person_unique.clone();

    client
        .execute(
            "INSERT INTO cal_event (id, calendar_id, title, content, location, start_time, \
             end_time, all_day, visibility, status, createor, master_id, create_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'OPEN', $10, $11, NOW())",
            &[
                &id,
                &calendar_id,
                &title,
                &content,
                &location,
                &start_time,
                &end_time,
                &all_day,
                &visibility,
                &person,
                &master_id,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(json!({
        "id": id,
        "calendarId": calendar_id,
        "title": title,
        "createor": person,
    }))))
}

/// DELETE /calendar_assemble_control/event/after/{id} —— 删除该事件之后（含）的所有重复实例
#[allow(non_snake_case)]
pub async fn event_delete_after(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> ApiResult {
    let sess = require_session(session)?;
    if !person_can_manage_event(&pool, &sess.person_unique, &id).await? {
        return Ok(Json(ActionResult::error(
            "forbidden: not event owner or admin",
        )));
    }
    let client = shared::db::acquire(&pool).await?;
    let anchor = client
        .query_opt(
            "SELECT master_id, start_time FROM cal_event WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let (master_id, start_time): (Option<String>, Option<String>) = match anchor {
        Some(r) => (r.get("master_id"), r.get("start_time")),
        None => return Ok(Json(ActionResult::error("event not found"))),
    };
    let n = match (master_id.as_deref(), start_time.as_deref()) {
        (Some(m), Some(s)) => client
            .execute(
                "DELETE FROM cal_event WHERE status = 'OPEN' AND master_id = $1 AND start_time >= $2",
                &[&m, &s],
            )
            .await,
        // 锚点 master_id 或 start_time 为 NULL 时严禁恒真谓词，只收口到锚点自身。
        _ => client
            .execute("DELETE FROM cal_event WHERE status = 'OPEN' AND id = $1", &[&id])
            .await,
    }
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(json!({ "deleted": n }))))
}

/// DELETE /calendar_assemble_control/event/all/{id} —— 删除该事件全部重复实例
#[allow(non_snake_case)]
pub async fn event_delete_all(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> ApiResult {
    let sess = require_session(session)?;
    if !person_can_manage_event(&pool, &sess.person_unique, &id).await? {
        return Ok(Json(ActionResult::error(
            "forbidden: not event owner or admin",
        )));
    }
    let client = shared::db::acquire(&pool).await?;
    let master_id: Option<String> = client
        .query_opt("SELECT master_id FROM cal_event WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|r| r.get("master_id"));
    let n = match master_id.as_deref() {
        Some(m) => {
            client
                .execute(
                    "DELETE FROM cal_event WHERE status = 'OPEN' AND master_id = $1",
                    &[&m],
                )
                .await
        }
        None => {
            client
                .execute(
                    "DELETE FROM cal_event WHERE status = 'OPEN' AND id = $1",
                    &[&id],
                )
                .await
        }
    }
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(json!({ "deleted": n }))))
}

/// PUT /calendar_assemble_control/event/list/filter —— 事件过滤列表
///
/// 请求体支持 `page`（从 1 起，缺省 1）与 `size`（1..=`CALENDAR_EVENT_PAGE_MAX`，
/// 缺省同值）；`page < 1`、`size` 越界与溢出偏移均返回 400，不静默截断。
/// 返回 `legacy_success(rows, count, size)`：`count` 是与行查询同谓词的独立
/// `COUNT(*)` 授权后总数，`size` 是生效页长。
#[allow(non_snake_case)]
pub async fn event_list_filter(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> ApiResult {
    let page = body_i64_field(&body, "page")?.unwrap_or(1);
    let size = body_i64_field(&body, "size")?.unwrap_or(EVENT_FILTER_PAGE_SIZE);
    if page < 1 {
        return Err(AppError::BadRequest(format!(
            "page must be >= 1, got {page}"
        )));
    }
    if !(1..=EVENT_FILTER_PAGE_SIZE).contains(&size) {
        return Err(AppError::BadRequest(format!(
            "size must be between 1 and {EVENT_FILTER_PAGE_SIZE}, got {size}"
        )));
    }
    let (size, offset) = shared::response::page_window(page, size)?;
    let client = shared::db::acquire(&pool).await?;
    let calendar_id: Option<String> = body
        .get("calendarId")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    // LIKE 模式绑定值转义，防 % _ 通配注入
    let title: Option<String> = body
        .get("title")
        .and_then(|v| v.as_str())
        .map(shared::db::escape_like);
    // O9：非管理员仅见「公开日历内事件 + 本人创建/本人日历内事件」
    // （原全局遍历可枚举他人私密日程标题，矩阵 canary 实证）
    let is_manager = require_person_is_manager(&pool, &session.person_unique).await?;
    let scope = if is_manager {
        ""
    } else {
        " AND (c.is_public = true OR e.createor = $3 OR c.createor = $3) \
           AND (COALESCE(e.visibility, 'PUBLIC') <> 'PRIVATE' OR e.createor = $3)"
    };
    let base_sql = format!(
        "FROM cal_event e LEFT JOIN cal_calendar c ON c.id = e.calendar_id \
         WHERE e.status = 'OPEN' \
           AND ($1::text IS NULL OR e.calendar_id = $1) \
           AND ($2::text IS NULL OR e.title ILIKE '%' || $2 || '%'){scope}"
    );
    let count_sql = format!("SELECT COUNT(*) AS c {base_sql}");
    let count_params: Vec<&(dyn deadpool_postgres::tokio_postgres::types::ToSql + Sync)> =
        if is_manager {
            vec![&calendar_id, &title]
        } else {
            vec![&calendar_id, &title, &session.person_unique]
        };
    let limit_idx = count_params.len() + 1;
    let offset_idx = count_params.len() + 2;
    let data_sql = format!(
        "SELECT e.id, e.calendar_id, e.title, e.content, e.location, e.start_time, e.end_time, \
         e.all_day, e.visibility, e.status, e.createor \
         {base_sql} \
         ORDER BY replace(e.start_time, ' ', 'T') ASC, e.id ASC LIMIT ${limit_idx}::bigint OFFSET ${offset_idx}::bigint"
    );
    let total: i64 = client
        .query_one(&count_sql, &count_params)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get("c");
    let mut data_params = count_params;
    data_params.push(&size);
    data_params.push(&offset);
    let rows = client
        .query(&data_sql, &data_params)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let items: Vec<Value> = rows.iter().map(event_row_to_value).collect();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(items),
        total,
        size,
    )))
}

/// 请求体整数字段（page/size）：缺少或 null 返回 None；非整数/非法语法 400。
fn body_i64_field(body: &Value, field: &str) -> Result<Option<i64>, AppError> {
    match body.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n.as_i64().map(Some).ok_or_else(|| {
            AppError::BadRequest(format!("{field} must be an integer between 1 and i64::MAX"))
        }),
        Some(Value::String(s)) => s.parse::<i64>().map(Some).map_err(|_| {
            AppError::BadRequest(format!("{field} must be an integer between 1 and i64::MAX"))
        }),
        Some(_) => Err(AppError::BadRequest(format!("{field} must be an integer"))),
    }
}

/// PUT /calendar_assemble_control/event/list/filter/sample —— 事件过滤样例（固定 LIMIT 10）
///
/// 语义明确为样例：不接受分页参数，返回最多 10 条；`count` 为样例条数而非授权后总数。
/// 全量分页请用 `/event/list/filter`。
#[allow(non_snake_case)]
pub async fn event_list_filter_sample(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let calendar_id: Option<String> = body
        .get("calendarId")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    // O9：与 event_list_filter 同口径收窄（原可枚举他人私密日程标题）
    let is_manager = require_person_is_manager(&pool, &session.person_unique).await?;
    let scope = if is_manager {
        ""
    } else {
        " AND (c.is_public = true OR e.createor = $2 OR c.createor = $2) \
           AND (COALESCE(e.visibility, 'PUBLIC') <> 'PRIVATE' OR e.createor = $2)"
    };
    let sql = format!(
        "SELECT e.id, e.calendar_id, e.title, e.start_time, e.status, e.createor \
         FROM cal_event e LEFT JOIN cal_calendar c ON c.id = e.calendar_id \
         WHERE e.status = 'OPEN' AND ($1::text IS NULL OR e.calendar_id = $1){scope} \
         ORDER BY replace(e.start_time, ' ', 'T') ASC, e.id ASC LIMIT 10"
    );
    let rows = if is_manager {
        client.query(&sql, &[&calendar_id]).await
    } else {
        client
            .query(&sql, &[&calendar_id, &session.person_unique])
            .await
    }
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let items: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<_, String>("id"),
                "calendarId": r.get::<_, Option<String>>("calendar_id").unwrap_or_default(),
                "title": r.get::<_, Option<String>>("title").unwrap_or_default(),
                "startTime": r.get::<_, Option<String>>("start_time"),
            })
        })
        .collect();
    let total_items = items.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(items),
        total_items as i64,
        0,
    )))
}

/// POST /calendar_assemble_control/event/list/filter/sample/manager —— 管理视角的事件样例
///
/// 语义明确为样例：仅管理员可用，固定 LIMIT 10；`count` 为样例条数。
#[allow(non_snake_case)]
pub async fn event_list_filter_sample_manager(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Json(body): Json<Value>,
) -> ApiResult {
    let is_manager = require_person_is_manager(&pool, &session.person_unique).await?;
    if !is_manager {
        return Ok(Json(ActionResult::error("forbidden: manager only")));
    }
    let client = shared::db::acquire(&pool).await?;
    let calendar_id: Option<String> = body
        .get("calendarId")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let rows = client
        .query(
            "SELECT id, calendar_id, title, start_time, createor \
             FROM cal_event \
             WHERE status = 'OPEN' AND ($1::text IS NULL OR calendar_id = $1) \
             ORDER BY replace(start_time, ' ', 'T') ASC, id ASC LIMIT 10",
            &[&calendar_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let items: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({
                "id": r.get::<_, String>("id"),
                "calendarId": r.get::<_, Option<String>>("calendar_id").unwrap_or_default(),
                "title": r.get::<_, Option<String>>("title").unwrap_or_default(),
                "createor": r.get::<_, Option<String>>("createor").unwrap_or_default(),
            })
        })
        .collect();
    let total_items = items.len();
    Ok(Json(ActionResult::legacy_success(
        Value::Array(items),
        total_items as i64,
        0,
    )))
}

/// POST /calendar_assemble_control/event/manage —— 事件管理（更新状态/可见性）
#[allow(non_snake_case)]
pub async fn event_manage(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> ApiResult {
    let sess = require_session(session)?;
    let id = body
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if id.is_empty() {
        return Ok(Json(ActionResult::error("id is required")));
    }
    if !person_can_manage_event(&pool, &sess.person_unique, &id).await? {
        return Ok(Json(ActionResult::error(
            "forbidden: not event owner or admin",
        )));
    }
    let client = shared::db::acquire(&pool).await?;
    let status = body
        .get("status")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let visibility = body
        .get("visibility")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let n = client
        .execute(
            "UPDATE cal_event SET status = COALESCE($2, status), visibility = COALESCE($3, visibility) \
             WHERE id = $1 AND status = 'OPEN'",
            &[&id, &status, &visibility],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("event not found")));
    }
    Ok(Json(ActionResult::success(json!({ "updated": n }))))
}

/// GET /calendar_assemble_control/event/rfc/{id} —— 返回事件 RFC2445(iCal) 文本
#[allow(non_snake_case)]
pub async fn event_rfc(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    Path(id): Path<String>,
) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let sql = format!(
        "SELECT e.id, e.title, e.start_time, e.end_time, e.location, e.rfc_text \
         FROM cal_event e LEFT JOIN cal_calendar c ON c.id = e.calendar_id \
         WHERE e.id = $1 AND e.status = 'OPEN' AND {}",
        event_read_predicate("$2")
    );
    let row = client
        .query_opt(&sql, &[&id, &session.person_unique])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(r) => {
            let rfc: Option<String> = r.get("rfc_text");
            let rfc = rfc.unwrap_or_else(|| {
                let title: Option<String> = r.get("title");
                let start: Option<String> = r.get("start_time");
                let end: Option<String> = r.get("end_time");
                let loc: Option<String> = r.get("location");
                format!(
                    "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:{}\r\nDTSTART:{}\r\nDTEND:{}\r\nLOCATION:{}\r\nEND:VEVENT\r\nEND:VCALENDAR",
                    title.unwrap_or_default(),
                    to_ical_datetime(start.as_deref()),
                    to_ical_datetime(end.as_deref()),
                    loc.unwrap_or_default()
                )
            });
            Ok(Json(ActionResult::success(json!({ "id": id, "rfc": rfc }))))
        }
        None => Err(AppError::Forbidden),
    }
}

/// DELETE /calendar_assemble_control/event/single/{id} —— 删除单个事件
#[allow(non_snake_case)]
pub async fn event_delete_single(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> ApiResult {
    let sess = require_session(session)?;
    if !person_can_manage_event(&pool, &sess.person_unique, &id).await? {
        return Ok(Json(ActionResult::error(
            "forbidden: not event owner or admin",
        )));
    }
    let client = shared::db::acquire(&pool).await?;
    let n = client
        .execute(
            "DELETE FROM cal_event WHERE id = $1 AND status = 'OPEN'",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("event not found")));
    }
    Ok(Json(ActionResult::success(json!({ "deleted": n }))))
}

/// PUT /calendar_assemble_control/event/update/after/{id} —— 更新该事件之后（含）的重复实例
#[allow(non_snake_case)]
pub async fn event_update_after(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let sess = require_session(session)?;
    if !person_can_manage_event(&pool, &sess.person_unique, &id).await? {
        return Ok(Json(ActionResult::error(
            "forbidden: not event owner or admin",
        )));
    }
    let client = shared::db::acquire(&pool).await?;
    let anchor = client
        .query_opt(
            "SELECT master_id, start_time FROM cal_event WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let (master_id, start_time): (Option<String>, Option<String>) = match anchor {
        Some(r) => (r.get("master_id"), r.get("start_time")),
        None => return Ok(Json(ActionResult::error("event not found"))),
    };
    let title = body
        .get("title")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let location = body
        .get("location")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let n = match (master_id.as_deref(), start_time.as_deref()) {
        (Some(m), Some(s)) => client
            .execute(
                "UPDATE cal_event SET title = COALESCE($3, title), location = COALESCE($4, location) \
                 WHERE status = 'OPEN' AND master_id = $1 AND start_time >= $2",
                &[&m, &s, &title, &location],
            )
            .await,
        _ => client
            .execute(
                "UPDATE cal_event SET title = COALESCE($2, title), location = COALESCE($3, location) \
                 WHERE status = 'OPEN' AND id = $1",
                &[&id, &title, &location],
            )
            .await,
    }
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(json!({ "updated": n }))))
}

/// PUT /calendar_assemble_control/event/update/all/{id} —— 更新该事件全部重复实例
#[allow(non_snake_case)]
pub async fn event_update_all(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let sess = require_session(session)?;
    if !person_can_manage_event(&pool, &sess.person_unique, &id).await? {
        return Ok(Json(ActionResult::error(
            "forbidden: not event owner or admin",
        )));
    }
    let client = shared::db::acquire(&pool).await?;
    let master_id: Option<String> = client
        .query_opt("SELECT master_id FROM cal_event WHERE id = $1", &[&id])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .and_then(|r| r.get("master_id"));
    let title = body
        .get("title")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let location = body
        .get("location")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let n = match master_id.as_deref() {
        Some(m) => client
            .execute(
                "UPDATE cal_event SET title = COALESCE($2, title), location = COALESCE($3, location) \
                 WHERE status = 'OPEN' AND master_id = $1",
                &[&m, &title, &location],
            )
            .await,
        None => client
            .execute(
                "UPDATE cal_event SET title = COALESCE($2, title), location = COALESCE($3, location) \
                 WHERE status = 'OPEN' AND id = $1",
                &[&id, &title, &location],
            )
            .await,
    }
    .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(json!({ "updated": n }))))
}

/// PUT /calendar_assemble_control/event/update/single/{id} —— 更新单个事件
#[allow(non_snake_case)]
pub async fn event_update_single(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> ApiResult {
    let sess = require_session(session)?;
    if !person_can_manage_event(&pool, &sess.person_unique, &id).await? {
        return Ok(Json(ActionResult::error(
            "forbidden: not event owner or admin",
        )));
    }
    let client = shared::db::acquire(&pool).await?;
    let title = body
        .get("title")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let content = body
        .get("content")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let location = body
        .get("location")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let start_time = body
        .get("startTime")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let end_time = body
        .get("endTime")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let n = client
        .execute(
            "UPDATE cal_event SET title = COALESCE($2, title), content = COALESCE($3, content), \
             location = COALESCE($4, location), start_time = COALESCE($5, start_time), \
             end_time = COALESCE($6, end_time) WHERE id = $1 AND status = 'OPEN'",
            &[&id, &title, &content, &location, &start_time, &end_time],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if n == 0 {
        return Ok(Json(ActionResult::error("event not found")));
    }
    Ok(Json(ActionResult::success(json!({ "updated": n }))))
}

/// POST /calendar_assemble_control/message —— 创建留言
#[allow(non_snake_case)]
pub async fn message_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> ApiResult {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let calendar_id = body
        .get("calendarId")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let title = body
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let msg_body = body
        .get("body")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let person = sess.person_unique.clone();
    client
        .execute(
            "INSERT INTO cal_message (id, calendar_id, title, body, person, create_time) \
             VALUES ($1, $2, $3, $4, $5, NOW())",
            &[&id, &calendar_id, &title, &msg_body, &person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(json!({
        "id": id,
        "calendarId": calendar_id,
        "title": title,
        "person": person,
    }))))
}

/// GET /calendar_assemble_control/message/list
///
/// 留言读端（t14）：此前只有 message_create 写 cal_message，calendar crate 内零 SELECT。
/// 归属门：必须带会话，只返回 person = 会话身份的留言。
pub async fn message_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> ApiResult {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, calendar_id, title, body, person, to_char(create_time, 'YYYY-MM-DD HH24:MI:SS') AS create_time \
             FROM cal_message WHERE person = $1 ORDER BY create_time DESC, id DESC",
            &[&sess.person_unique],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            json!({
                "id": row.get::<_, String>("id"),
                "calendarId": row.get::<_, Option<String>>("calendar_id"),
                "title": row.get::<_, Option<String>>("title"),
                "body": row.get::<_, Option<String>>("body"),
                "person": row.get::<_, Option<String>>("person"),
                "createTime": row.get::<_, Option<String>>("create_time"),
            })
        })
        .collect();

    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        0,
    )))
}

/// POST /calendar_assemble_control/setting —— 创建设置
#[allow(non_snake_case)]
pub async fn setting_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(body): Json<Value>,
) -> ApiResult {
    require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let code = body
        .get("code")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    // 请求校验（O10）：code 有唯一约束 uq_cal_setting_code——空串首插成功、再插 23505 → 500；
    // 空 code 属请求缺陷，400 指认字段。
    if code.is_empty() {
        return Err(AppError::BadRequest("code 必填".into()));
    }
    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let description = body
        .get("description")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let value = body
        .get("value")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let order_no = shared::input_validation::json_i32_field(&body, "order")
        .map_err(|e| AppError::BadRequest(e.to_string()))?
        .unwrap_or(0);
    let person = body
        .get("person")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let inserted = client
        .execute(
            "INSERT INTO cal_setting (id, code, name, description, value, order_no, person, create_time) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, NOW()) \
             ON CONFLICT (code) DO NOTHING",
            &[&id, &code, &name, &description, &value, &order_no, &person],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if inserted == 0 {
        return Err(AppError::BadRequest("code already exists".to_string()));
    }
    Ok(Json(ActionResult::success(json!({
        "id": id,
        "code": code,
        "name": name,
    }))))
}

/// GET /calendar_assemble_control/setting/code/{code} —— 按 code 查询设置
#[allow(non_snake_case)]
pub async fn setting_get_by_code(pool: Extension<Pool>, Path(code): Path<String>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, code, name, description, value, order_no, person \
             FROM cal_setting WHERE code = $1",
            &[&code],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(r) => Ok(Json(ActionResult::success(json!({
            "id": r.get::<_, String>("id"),
            "code": r.get::<_, String>("code"),
            "name": r.get::<_, Option<String>>("name").unwrap_or_default(),
            "description": r.get::<_, Option<String>>("description").unwrap_or_default(),
            "value": r.get::<_, Option<String>>("value").unwrap_or_default(),
            "order": r.get::<_, i32>("order_no"),
        })))),
        None => Ok(Json(ActionResult::error("setting not found"))),
    }
}

/// GET /calendar_assemble_control/setting/{id} —— 按 id 查询设置
#[allow(non_snake_case)]
pub async fn setting_get(pool: Extension<Pool>, Path(id): Path<String>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, code, name, description, value, order_no, person \
             FROM cal_setting WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    match row {
        Some(r) => Ok(Json(ActionResult::success(json!({
            "id": r.get::<_, String>("id"),
            "code": r.get::<_, String>("code"),
            "name": r.get::<_, Option<String>>("name").unwrap_or_default(),
            "description": r.get::<_, Option<String>>("description").unwrap_or_default(),
            "value": r.get::<_, Option<String>>("value").unwrap_or_default(),
            "order": r.get::<_, i32>("order_no"),
        })))),
        None => Ok(Json(ActionResult::error("setting not found"))),
    }
}

/// GET /calendar_assemble_control/test/1 —— 连通性自检
#[allow(non_snake_case)]
pub async fn test_1(pool: Extension<Pool>) -> ApiResult {
    let client = shared::db::acquire(&pool).await?;
    let ok: bool = client
        .query_one("SELECT 1 AS v", &[])
        .await
        .map(|r| r.get::<_, i32>("v") == 1)
        .unwrap_or(false);
    Ok(Json(ActionResult::success(json!({ "ok": ok }))))
}

#[cfg(test)]
mod t6_calendar_u2_tests {
    use super::event_read_predicate;

    fn production_source() -> &'static str {
        include_str!("u2.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap_or("")
    }

    #[test]
    fn t562_batch_predicates_have_no_null_master_tautology() {
        assert!(
            !production_source().contains("($1::text IS NULL OR master_id = $1)"),
            "master_id 为 NULL 时析取恒真会退化为全表越权删改"
        );
    }

    #[test]
    fn t563_event_read_predicate_filters_private_visibility() {
        assert!(
            event_read_predicate("$2").contains("COALESCE(e.visibility, 'PUBLIC') <> 'PRIVATE'"),
            "公开日历上的他人 PRIVATE 事件必须被读谓词排除"
        );
    }

    #[test]
    fn t547_setting_create_bounds_order_no() {
        let src = production_source();
        let start = src.find("pub async fn setting_create(").unwrap();
        assert!(
            src[start..].contains("json_i32_field") || src[start..].contains("i32::try_from"),
            "setting_create 必须在收窄为 i32 前校验范围"
        );
    }
}
