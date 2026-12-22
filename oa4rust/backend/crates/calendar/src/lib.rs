// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{Json, extract::Extension};
use deadpool_postgres::Pool;
use serde::{Deserialize, Serialize};
use shared::{error::AppError, response::ActionResult};

/// 会话存在档门：无会话（Option<Extension<Session>> = None）→ 401。
fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

/// 日历列表分页上限（公开/我的）。
pub const CALENDAR_LIST_LIMIT: i64 = 50;
/// 事件列表分页上限（与 ORM 版 calendar_core_entity 的口径对齐）。
pub const CALENDAR_EVENT_PAGE_MAX: i64 = 100;

/// 日历访问意图：Read = 可见即可；Write = 必须属主/admin。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarAccess {
    Read,
    Write,
}

/// 打开中的日历行（helper 内部）。
struct OpenCalendar {
    createor: String,
    is_public: bool,
}

/// 统一日历访问门（t155）：
/// - 不存在 / CLOSED / deleted_at 非空 → 404（Read/Write 一致）；
/// - Read：公开日历匿名可读；私有需会话 + 属主/admin，非属主 404 防枚举；
/// - Write：必须有会话；属主/admin 放行；公开日历非属主 403，私有非属主 404。
pub async fn require_calendar_access(
    pool: &Pool,
    session: Option<&shared::session::Session>,
    calendar_id: &str,
    access: CalendarAccess,
) -> Result<(), AppError> {
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(
            "SELECT id, createor, is_public FROM CAL_CALENDAR WHERE id=$1 AND status='OPEN' AND deleted_at IS NULL",
            &[&calendar_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Err(AppError::NotFound);
    };
    let cal = OpenCalendar {
        createor: row.get::<_, Option<String>>("createor").unwrap_or_default(),
        is_public: row.get::<_, Option<bool>>("is_public").unwrap_or(false),
    };

    match access {
        CalendarAccess::Read if cal.is_public => Ok(()),
        CalendarAccess::Read => {
            let sess = session.ok_or(AppError::Unauthorized)?;
            authorize_calendar_owner(pool, sess, &cal.createor, true).await
        }
        CalendarAccess::Write => {
            let sess = session.ok_or(AppError::Unauthorized)?;
            authorize_calendar_owner(pool, sess, &cal.createor, !cal.is_public).await
        }
    }
}

/// 属主门：空属主（遗留行）仅 admin；非空走 shared::middleware::require_owner。
/// deny_as_not_found 把「存在但无权」折叠成 404，防资源枚举。
async fn authorize_calendar_owner(
    pool: &Pool,
    sess: &shared::session::Session,
    createor: &str,
    deny_as_not_found: bool,
) -> Result<(), AppError> {
    if createor.trim().is_empty() {
        return if shared::middleware::is_admin(pool, &sess.person_unique).await {
            Ok(())
        } else if deny_as_not_found {
            Err(AppError::NotFound)
        } else {
            Err(AppError::Forbidden)
        };
    }
    match shared::middleware::require_owner(&pool, &sess, &createor).await {
        Ok(()) => Ok(()),
        Err(AppError::Forbidden) if deny_as_not_found => Err(AppError::NotFound),
        Err(e) => Err(e),
    }
}

/// target 仅允许：空 / "person" / 本人；admin 可设任意。
async fn authorize_calendar_target(
    pool: &Pool,
    sess: &shared::session::Session,
    target: &str,
) -> Result<(), AppError> {
    let t = target.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("person") || t.eq_ignore_ascii_case(&sess.person_unique)
    {
        return Ok(());
    }
    if shared::middleware::is_admin(pool, &sess.person_unique).await {
        return Ok(());
    }
    Err(AppError::Forbidden)
}

/// visibility 白名单（缺省 PUBLIC）。
fn normalize_visibility(raw: Option<&str>) -> Result<String, AppError> {
    match raw.map(|s| s.trim().to_ascii_uppercase()) {
        None => Ok("PUBLIC".to_string()),
        Some(v) if v == "PUBLIC" || v == "PRIVATE" => Ok(v),
        Some(other) => Err(AppError::BadRequest(format!(
            "unsupported visibility: {other}"
        ))),
    }
}

/// status 白名单（缺省沿用现值）。
fn normalize_status(raw: Option<&str>) -> Result<Option<String>, AppError> {
    match raw.map(|s| s.trim().to_ascii_uppercase()) {
        None => Ok(None),
        Some(v) if v == "OPEN" || v == "CLOSED" => Ok(Some(v)),
        Some(other) => Err(AppError::BadRequest(format!(
            "unsupported status: {other}"
        ))),
    }
}

pub mod routes;

#[cfg(test)]
mod security_gate_tests;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

#[derive(Debug, Serialize)]
pub struct CalendarItem {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub calendar_type: String,
    pub target: String,
    pub color: String,
    pub description: Option<String>,
    pub source: Option<String>,
    pub createor: String,
    #[serde(rename = "isPublic")]
    pub is_public: bool,
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct MyCalendarResponse {
    pub my_calendars: Vec<CalendarItem>,
    pub unit_calendars: Vec<CalendarItem>,
    pub follow_calendars: Vec<CalendarItem>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCalendarRequest {
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub calendar_type: Option<String>,
    pub target: Option<String>,
    pub color: Option<String>,
    pub description: Option<String>,
    pub source: Option<String>,
    pub createor: Option<String>,
    pub is_public: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCalendarRequest {
    pub id: Option<String>,
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub calendar_type: Option<String>,
    pub target: Option<String>,
    pub color: Option<String>,
    pub description: Option<String>,
    pub is_public: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct DeleteCalendarRequest {
    pub id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub id: String,
    pub calendar_id: String,
    pub title: String,
    pub content: Option<String>,
    pub location: Option<String>,
    pub start_time: String,
    pub end_time: String,
    pub all_day: bool,
    pub visibility: String,
    pub status: String,
    pub createor: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateEventRequest {
    // 桌面 CalendarApp.vue 与移动 calendar.vue 均发 camelCase（calendarId/startTime/
    // endTime）——无 alias 时全部 Option 落 None，event_create 直接 400
    // 「calendarId is required」，两端建事件实跑必败（轮74 修复）。camelCase alias
    // 兼容既有 snake_case 调用方（如 desktop 部分路径发 calendar_id）。
    #[serde(alias = "calendarId")]
    pub calendar_id: Option<String>,
    pub title: Option<String>,
    pub content: Option<String>,
    pub location: Option<String>,
    #[serde(alias = "startTime")]
    pub start_time: Option<String>,
    #[serde(alias = "endTime")]
    pub end_time: Option<String>,
    #[serde(alias = "allDay")]
    pub all_day: Option<bool>,
    pub visibility: Option<String>,
    pub createor: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateEventRequest {
    pub id: Option<String>,
    pub title: Option<String>,
    pub content: Option<String>,
    pub location: Option<String>,
    #[serde(alias = "startTime")]
    pub start_time: Option<String>,
    #[serde(alias = "endTime")]
    pub end_time: Option<String>,
    #[serde(alias = "allDay")]
    pub all_day: Option<bool>,
    pub visibility: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DeleteEventRequest {
    pub id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ListEventsRequest {
    pub calendar_id: Option<String>,
}

#[allow(non_snake_case)]
pub async fn calendar_list_public(
    pool: Extension<Pool>,
) -> Result<Json<ActionResult<Vec<CalendarItem>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, type, target, color, description, source, createor, is_public, status \
             FROM CAL_CALENDAR WHERE is_public = true AND status = 'OPEN' AND deleted_at IS NULL \
             ORDER BY create_time DESC LIMIT $1",
            &[&CALENDAR_LIST_LIMIT],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<CalendarItem> = rows
        .iter()
        .map(|row| CalendarItem {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            name: row.get::<_, Option<String>>("name").unwrap_or_default(),
            calendar_type: row.get::<_, Option<String>>("type").unwrap_or_default(),
            target: row.get::<_, Option<String>>("target").unwrap_or_default(),
            color: row.get::<_, Option<String>>("color").unwrap_or_default(),
            description: row.get("description"),
            source: row.get("source"),
            createor: row.get::<_, Option<String>>("createor").unwrap_or_default(),
            is_public: row.get::<_, Option<bool>>("is_public").unwrap_or(false),
            status: row.get::<_, Option<String>>("status").unwrap_or_default(),
        })
        .collect();

    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn calendar_list_my(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<MyCalendarResponse>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            "SELECT id, name, type, target, color, description, source, createor, is_public, status \
             FROM CAL_CALENDAR \
             WHERE status = 'OPEN' AND deleted_at IS NULL AND (createor = $1 OR target = $1) \
             ORDER BY create_time DESC LIMIT $2",
            &[&actor, &CALENDAR_LIST_LIMIT],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let mut my_calendars = Vec::new();
    let mut unit_calendars = Vec::new();

    for row in rows.iter() {
        let calendar_type: String = row.get::<_, Option<String>>("type").unwrap_or_default();
        let item = CalendarItem {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            name: row.get::<_, Option<String>>("name").unwrap_or_default(),
            calendar_type,
            target: row.get::<_, Option<String>>("target").unwrap_or_default(),
            color: row.get::<_, Option<String>>("color").unwrap_or_default(),
            description: row.get("description"),
            source: row.get("source"),
            createor: row.get::<_, Option<String>>("createor").unwrap_or_default(),
            is_public: row.get::<_, Option<bool>>("is_public").unwrap_or(false),
            status: row.get::<_, Option<String>>("status").unwrap_or_default(),
        };

        if item.calendar_type.eq_ignore_ascii_case("UNIT") {
            unit_calendars.push(item);
        } else {
            my_calendars.push(item);
        }
    }

    let response = MyCalendarResponse {
        my_calendars,
        unit_calendars,
        follow_calendars: Vec::new(),
    };

    Ok(Json(ActionResult::success(response)))
}

#[allow(non_snake_case)]
pub async fn calendar_get(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<CalendarItem>>, AppError> {
    // t155：读取面统一走 helper——公开日历匿名可读；私有需会话 + 属主/admin，
    // 非属主与不存在/关闭/软删同为 404（防枚举）。O9/O29 的口径由 helper 继承：
    // is_public 为 NULL 按 false（私有）处理。
    require_calendar_access(
        &pool,
        session.as_ref().map(|Extension(s)| s),
        &id,
        CalendarAccess::Read,
    )
    .await?;

    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            "SELECT id, name, type, target, color, description, source, createor, is_public, status \
             FROM CAL_CALENDAR WHERE id = $1 AND status = 'OPEN' AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        // helper 已判定可见；此处仅防并发删除。
        return Err(AppError::NotFound);
    };

    let item = CalendarItem {
        id: row.get::<_, Option<String>>("id").unwrap_or_default(),
        name: row.get::<_, Option<String>>("name").unwrap_or_default(),
        calendar_type: row.get::<_, Option<String>>("type").unwrap_or_default(),
        target: row.get::<_, Option<String>>("target").unwrap_or_default(),
        color: row.get::<_, Option<String>>("color").unwrap_or_default(),
        description: row.get("description"),
        source: row.get("source"),
        createor: row.get::<_, Option<String>>("createor").unwrap_or_default(),
        is_public: row.get::<_, Option<bool>>("is_public").unwrap_or(false),
        status: row.get::<_, Option<String>>("status").unwrap_or_default(),
    };

    Ok(Json(ActionResult::success(item)))
}

#[allow(non_snake_case)]
pub async fn calendar_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(req): axum::extract::Json<CreateCalendarRequest>,
) -> Result<Json<ActionResult<CalendarItem>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let name = req
        .name
        .ok_or_else(|| AppError::BadRequest("name is required".to_string()))?;
    let calendar_type = req
        .calendar_type
        .ok_or_else(|| AppError::BadRequest("type is required".to_string()))?;
    let target = req.target.unwrap_or_else(|| "person".to_string());
    // t155：target 是共享归属，非 admin 只能指向本人/"person"，防伪造。
    authorize_calendar_target(&pool, &sess, &target).await?;
    let color = req.color.unwrap_or_else(|| "#1462be".to_string());
    let description = req.description;
    let source = req.source;
    // 属主以会话登录人为事实源（客户端 createor 可伪造，安全审计 2026-10 二轮）。
    let createor = sess.person_unique.clone();
    let is_public = req.is_public.unwrap_or(false);

    let id = uuid::Uuid::new_v4().to_string();

    client
        .execute(
            "INSERT INTO CAL_CALENDAR (id, name, type, target, color, description, source, createor, is_public, status) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'OPEN')",
            &[&id, &name, &calendar_type, &target, &color, &description, &source, &createor, &is_public],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let item = CalendarItem {
        id,
        name,
        calendar_type,
        target,
        color,
        description,
        source,
        createor,
        is_public,
        status: "OPEN".to_string(),
    };

    Ok(Json(ActionResult::success(item)))
}

#[allow(non_snake_case)]
pub async fn calendar_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Json(req): axum::extract::Json<UpdateCalendarRequest>,
) -> Result<Json<ActionResult<CalendarItem>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let id = req
        .id
        .ok_or_else(|| AppError::BadRequest("id is required".to_string()))?;

    // t155：Write 门替换「createor 非空才校验」——空属主遗留行仅 admin，
    // 公开日历非属主 403，私有非属主/缺失/关闭/软删 404。
    require_calendar_access(&pool, Some(&session), &id, CalendarAccess::Write).await?;

    let existing = client
        .query_opt(
            "SELECT id, name, type, target, color, description, source, createor, is_public, status \
             FROM CAL_CALENDAR WHERE id = $1 AND status = 'OPEN' AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(existing) = existing else {
        return Err(AppError::NotFound);
    };

    let createor: String = existing
        .get::<_, Option<String>>("createor")
        .unwrap_or_default();

    let name = req.name.unwrap_or_else(|| existing.get("name"));
    let calendar_type = req.calendar_type.unwrap_or_else(|| existing.get("type"));
    let target = match req.target {
        Some(t) => {
            authorize_calendar_target(&pool, &session, &t).await?;
            t
        }
        None => existing.get("target"),
    };
    let color = req.color.unwrap_or_else(|| existing.get("color"));
    let description = req.description.or_else(|| existing.get("description"));
    let is_public = req.is_public.unwrap_or_else(|| existing.get("is_public"));
    let status: String = existing
        .get::<_, Option<String>>("status")
        .unwrap_or_default();
    let source: Option<String> = existing.get("source");

    client
        .execute(
            "UPDATE CAL_CALENDAR SET name = $1, type = $2, target = $3, color = $4, description = $5, is_public = $6 \
             WHERE id = $7",
            &[&name, &calendar_type, &target, &color, &description, &is_public, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let item = CalendarItem {
        id,
        name,
        calendar_type,
        target,
        color,
        description,
        source,
        createor,
        is_public,
        status,
    };

    Ok(Json(ActionResult::success(item)))
}

#[allow(non_snake_case)]
pub async fn calendar_remove(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Json(req): axum::extract::Json<DeleteCalendarRequest>,
) -> Result<Json<ActionResult<CalendarItem>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let id = req
        .id
        .ok_or_else(|| AppError::BadRequest("id is required".to_string()))?;

    // t155：与 update 同口径的 Write 门。
    require_calendar_access(&pool, Some(&session), &id, CalendarAccess::Write).await?;

    let existing = client
        .query_opt(
            "SELECT id, name, type, target, color, description, source, createor, is_public, status \
             FROM CAL_CALENDAR WHERE id = $1 AND status = 'OPEN' AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(existing) = existing else {
        return Err(AppError::NotFound);
    };

    client
        .execute(
            "UPDATE CAL_CALENDAR SET status = 'CLOSED' WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let item = CalendarItem {
        id: existing.get("id"),
        name: existing.get("name"),
        calendar_type: existing.get("type"),
        target: existing.get("target"),
        color: existing.get("color"),
        description: existing.get("description"),
        source: existing.get("source"),
        createor: existing.get("createor"),
        is_public: existing.get("is_public"),
        status: "CLOSED".to_string(),
    };

    Ok(Json(ActionResult::success(item)))
}

#[allow(non_snake_case)]
pub async fn event_create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Json(req): axum::extract::Json<CreateEventRequest>,
) -> Result<Json<ActionResult<CalendarEvent>>, AppError> {
    let sess = require_session(session)?;
    let client = shared::db::acquire(&pool).await?;

    let calendar_id = req
        .calendar_id
        .ok_or_else(|| AppError::BadRequest("calendarId is required".to_string()))?;
    // t155：事件写入前先过目标日历的 Write 门（公开日历也仅属主/admin 可写）。
    require_calendar_access(&pool, Some(&sess), &calendar_id, CalendarAccess::Write).await?;
    let title = req
        .title
        .ok_or_else(|| AppError::BadRequest("title is required".to_string()))?;
    let content = req.content;
    let location = req.location;
    let start_time = req
        .start_time
        .ok_or_else(|| AppError::BadRequest("startTime is required".to_string()))?;
    let end_time = req
        .end_time
        .ok_or_else(|| AppError::BadRequest("endTime is required".to_string()))?;
    let all_day = req.all_day.unwrap_or(false);
    // t155：visibility 白名单（PUBLIC/PRIVATE），非法值 400。
    let visibility = normalize_visibility(req.visibility.as_deref())?;
    // 属主以会话登录人为事实源（客户端 createor 可伪造，安全审计 2026-10 二轮）。
    let createor = sess.person_unique.clone();

    let id = uuid::Uuid::new_v4().to_string();

    client
        .execute(
            "INSERT INTO CAL_EVENT (id, calendar_id, title, content, location, start_time, end_time, all_day, visibility, status, createor) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'OPEN', $10)",
            &[&id, &calendar_id, &title, &content, &location, &start_time, &end_time, &all_day, &visibility, &createor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let event = CalendarEvent {
        id,
        calendar_id,
        title,
        content,
        location,
        start_time,
        end_time,
        all_day,
        visibility,
        status: "OPEN".to_string(),
        createor,
    };

    Ok(Json(ActionResult::success(event)))
}

#[allow(non_snake_case)]
pub async fn event_update(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Json(req): axum::extract::Json<UpdateEventRequest>,
) -> Result<Json<ActionResult<CalendarEvent>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let id = req
        .id
        .ok_or_else(|| AppError::BadRequest("id is required".to_string()))?;

    let existing = client
        .query_opt(
            "SELECT id, calendar_id, title, content, location, start_time, end_time, all_day, visibility, status, createor \
             FROM CAL_EVENT WHERE id = $1 AND status = 'OPEN'",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(existing) = existing else {
        return Err(AppError::NotFound);
    };

    // t155：先对事件所属日历做 Write 门，再校验事件自身属主；cal_event.createor
    // 可空，NULL 属主仅 admin 可改（helper 内空属主分支）。
    let calendar_id: String = existing
        .get::<_, Option<String>>("calendar_id")
        .unwrap_or_default();
    require_calendar_access(&pool, Some(&session), &calendar_id, CalendarAccess::Write).await?;
    let createor: String = existing
        .get::<_, Option<String>>("createor")
        .unwrap_or_default();
    authorize_calendar_owner(&pool, &session, &createor, false).await?;

    let title = req.title.unwrap_or_else(|| existing.get("title"));
    let content = req.content.or_else(|| existing.get("content"));
    let location = req.location.or_else(|| existing.get("location"));
    let start_time = req
        .start_time
        // start_time/end_time 可空 TEXT：非 Option 解码遇 NULL 会 panic，NULL 按空串。
        .unwrap_or_else(|| {
            existing
                .get::<_, Option<String>>("start_time")
                .unwrap_or_default()
        });
    let end_time = req.end_time.unwrap_or_else(|| {
        existing
            .get::<_, Option<String>>("end_time")
            .unwrap_or_default()
    });
    let all_day = req.all_day.unwrap_or_else(|| existing.get("all_day"));
    // t155：visibility/status 白名单，且写入前统一大写。
    let visibility = match req.visibility {
        Some(raw) => normalize_visibility(Some(&raw))?,
        None => existing
            .get::<_, Option<String>>("visibility")
            .unwrap_or_else(|| "PUBLIC".to_string()),
    };
    let status = match normalize_status(req.status.as_deref())? {
        Some(v) => v,
        None => existing
            .get::<_, Option<String>>("status")
            .unwrap_or_else(|| "OPEN".to_string()),
    };

    client
        .execute(
            "UPDATE CAL_EVENT SET title = $1, content = $2, location = $3, start_time = $4, end_time = $5, all_day = $6, visibility = $7, status = $8 \
             WHERE id = $9",
            &[&title, &content, &location, &start_time, &end_time, &all_day, &visibility, &status, &id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let event = CalendarEvent {
        id,
        calendar_id,
        title,
        content,
        location,
        start_time,
        end_time,
        all_day,
        visibility,
        status,
        createor,
    };

    Ok(Json(ActionResult::success(event)))
}

#[allow(non_snake_case)]
pub async fn event_remove(
    pool: Extension<Pool>,
    session: Extension<shared::session::Session>,
    axum::extract::Json(req): axum::extract::Json<DeleteEventRequest>,
) -> Result<Json<ActionResult<CalendarEvent>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let id = req
        .id
        .ok_or_else(|| AppError::BadRequest("id is required".to_string()))?;

    let existing = client
        .query_opt(
            "SELECT id, calendar_id, title, content, location, start_time, end_time, all_day, visibility, status, createor \
             FROM CAL_EVENT WHERE id = $1 AND status = 'OPEN'",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(existing) = existing else {
        return Err(AppError::NotFound);
    };

    // t155：与 event_update 同口径（日历 Write 门 + 事件属主门）。
    let calendar_id: String = existing
        .get::<_, Option<String>>("calendar_id")
        .unwrap_or_default();
    require_calendar_access(&pool, Some(&session), &calendar_id, CalendarAccess::Write).await?;
    let createor: String = existing
        .get::<_, Option<String>>("createor")
        .unwrap_or_default();
    authorize_calendar_owner(&pool, &session, &createor, false).await?;

    client
        .execute(
            "UPDATE CAL_EVENT SET status = 'CLOSED' WHERE id = $1",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let event = CalendarEvent {
        id: existing.get("id"),
        calendar_id: existing.get("calendar_id"),
        title: existing.get("title"),
        content: existing.get("content"),
        location: existing.get("location"),
        start_time: existing.get("start_time"),
        end_time: existing.get("end_time"),
        all_day: existing.get("all_day"),
        visibility: existing.get("visibility"),
        status: "CLOSED".to_string(),
        createor: existing.get("createor"),
    };

    Ok(Json(ActionResult::success(event)))
}

#[allow(non_snake_case)]
pub async fn event_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(calendar_id): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Vec<CalendarEvent>>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    // t155：读取面统一走 helper（R602 口径保留并收紧）——缺失/关闭/软删 404、
    // 私有非属主 404、公开日历匿名可读。管理权（属主/admin）可看全部事件；
    // 其余人只看 PUBLIC 与自己创建的 PRIVATE 事件，并受分页上限约束。
    let sess = session.as_ref().map(|Extension(s)| s);
    require_calendar_access(&pool, sess, &calendar_id, CalendarAccess::Read).await?;
    let can_manage = require_calendar_access(&pool, sess, &calendar_id, CalendarAccess::Write)
        .await
        .is_ok();
    let actor = sess.map(|s| s.person_unique.clone());

    let rows = client
        .query(
            "SELECT id, calendar_id, title, content, location, start_time, end_time, all_day, visibility, status, createor \
             FROM CAL_EVENT WHERE calendar_id = $1 AND status = 'OPEN' \
             AND ($2 OR COALESCE(visibility, 'PUBLIC') <> 'PRIVATE' OR createor = $3) \
             ORDER BY start_time ASC LIMIT $4",
            &[&calendar_id, &can_manage, &actor, &CALENDAR_EVENT_PAGE_MAX],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<CalendarEvent> = rows
        .iter()
        .map(|row| CalendarEvent {
            id: row.get::<_, Option<String>>("id").unwrap_or_default(),
            calendar_id: row.get("calendar_id"),
            title: row.get("title"),
            content: row.get("content"),
            location: row.get("location"),
            start_time: row.get("start_time"),
            end_time: row.get("end_time"),
            all_day: row.get("all_day"),
            visibility: row.get("visibility"),
            status: row.get::<_, Option<String>>("status").unwrap_or_default(),
            createor: row.get::<_, Option<String>>("createor").unwrap_or_default(),
        })
        .collect();

    Ok(Json(ActionResult::success(data)))
}

pub use routes::calendar_router;

pub fn router(pool: deadpool_postgres::Pool) -> axum::Router {
    crate::calendar_router(pool)
}
