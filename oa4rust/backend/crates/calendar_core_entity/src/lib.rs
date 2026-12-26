// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    Json as AxumJson, Router,
    extract::{Extension, Json, Path},
    routing::{get, post},
};
use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, DbBackend,
    EntityTrait, ExprTrait, QueryFilter, QueryOrder, QuerySelect, Set, Statement,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared::{
    calendar_access::{
        CALENDAR_EVENT_PAGE_MAX, CALENDAR_LIST_LIMIT, CalendarAccess, X_CALENDAR_BY_ID_SQL,
        calendar_target_allowed, calendar_writable, normalize_status, normalize_visibility,
    },
    error::AppError,
    response::{ActionResult, option_to_json},
    session::Session,
};

pub mod dto;
pub mod entities;
pub mod routes;

use crate::dto::data_list_row::DataListRow;
use entities::{cal_calendar, cal_event};

/// 安全审计（round4-b70）：calendar/event 6 把 sea_orm CRUD 真写收"会话存在档"门禁。
/// 无会话（Option<Extension<Session>> = None）→ 401，门置于首个 DB 访问
/// （`Entity::find_by_id` / `ActiveModel::insert/update`）之前，杜绝匿名写
/// `cal_calendar` / `cal_event`。这些是 sea_orm ORM 写，审计尺子"含写"指标
/// 不可见（ORM-blindness，见 §五 尺子缺陷 28），R7 降但含写不变属预期。
fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

/// 归属判定（写面）：`createor = 会话身份` 放行，管理员放行，其余 403。
/// 与读侧 `CALENDAR_READ_PREDICATE` 的 admin EXISTS 同源。
async fn actor_is_admin(db: &DatabaseConnection, actor: &str) -> Result<bool, AppError> {
    let sql = format!(
        "SELECT EXISTS(\
         SELECT 1 FROM auth_person p \
           JOIN auth_person_role pr ON pr.person_id = p.id \
           JOIN auth_role r ON r.id = pr.role_id \
          WHERE p.id = {} \
            AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false) AS is_admin",
        shared::identity::resolve_expr("$1")
    );
    match db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            sql,
            vec![actor.into()],
        ))
        .await
    {
        Ok(Some(row)) => row
            .try_get::<bool>("", "is_admin")
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e)),
        Ok(None) => Ok(false),
        Err(e) => Err(AppError::internal_with_source(
            concat!(file!(), ":", line!()),
            e,
        )),
    }
}

async fn require_owner(db: &DatabaseConnection, owner: &str, actor: &str) -> Result<(), AppError> {
    // t159（O5）：与 API 版 shared_http::middleware::require_owner 同口径——trim + 小写归一；
    // 空属主（遗留行）仅 admin。
    if calendar_writable(owner, actor, false) {
        return Ok(());
    }
    if actor_is_admin(db, actor).await? {
        return Ok(());
    }
    Err(AppError::Forbidden)
}

/// 属主门：`deny_as_not_found` 把「存在但无权」折叠成 404，防资源枚举（同 t155 API 版）。
/// 保留 `require_owner(&db.0, &owner, &actor)` 显式调用（r602 契约断言）。
async fn authorize_calendar_owner(
    db: &DatabaseConnection,
    session: &Session,
    owner: String,
    deny_as_not_found: bool,
) -> Result<(), AppError> {
    let actor = session.person_unique.clone();
    let db = Extension(db.clone());
    match require_owner(&db.0, &owner, &actor).await {
        Ok(()) => Ok(()),
        Err(AppError::Forbidden) if deny_as_not_found => Err(AppError::NotFound),
        Err(e) => Err(e),
    }
}

/// 统一日历访问门（t159，与 t155 SQL 版同语义）：
/// - 不存在 / CLOSED / deleted_at 非空 → 404；
/// - Read：公开匿名可读；私有需会话 + 属主/admin，非属主 404；
/// - Write：必须有会话；属主/admin 放行；公开非属主 403，私有非属主 404。
async fn require_calendar_access(
    db: &DatabaseConnection,
    session: Option<&Session>,
    calendar_id: &str,
    access: CalendarAccess,
) -> Result<(), AppError> {
    let row = db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            X_CALENDAR_BY_ID_SQL,
            vec![calendar_id.into()],
        ))
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        return Err(AppError::NotFound);
    };
    let owner: String = row
        .try_get::<Option<String>>("", "createor")
        .unwrap_or(None)
        .unwrap_or_default();
    let target: String = row
        .try_get::<Option<String>>("", "target")
        .unwrap_or(None)
        .unwrap_or_default();
    let is_public: bool = row
        .try_get::<Option<bool>>("", "is_public")
        .unwrap_or(None)
        .unwrap_or(false);

    match access {
        CalendarAccess::Read if is_public => Ok(()),
        CalendarAccess::Read => {
            let sess = session.ok_or(AppError::Unauthorized)?;
            if shared::calendar_access::calendar_visible(
                is_public,
                &owner,
                &target,
                &sess.person_unique,
                false,
            ) || actor_is_admin(db, &sess.person_unique).await?
            {
                return Ok(());
            }
            Err(AppError::NotFound)
        }
        CalendarAccess::Write => {
            let sess = session.ok_or(AppError::Unauthorized)?;
            authorize_calendar_owner(db, sess, owner, !is_public).await
        }
    }
}

/// target 仅允许：空 / "person" / 本人；admin 可设任意（同 t155 API 版）。
async fn authorize_calendar_target(
    db: &DatabaseConnection,
    actor: &str,
    target: &str,
) -> Result<(), AppError> {
    if calendar_target_allowed(target, actor) {
        return Ok(());
    }
    if actor_is_admin(db, actor).await? {
        return Ok(());
    }
    Err(AppError::Forbidden)
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct CalendarItem {
    pub id: String,
    pub name: String,
    pub calendar_type: String,
    pub target: String,
    pub color: String,
    pub description: Option<String>,
    pub createor: String,
    pub is_public: bool,
    pub status: String,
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

#[derive(Debug, Serialize, Deserialize, Clone)]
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
    pub calendar_id: Option<String>,
    pub title: Option<String>,
    pub content: Option<String>,
    pub location: Option<String>,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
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
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    pub all_day: Option<bool>,
    pub visibility: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DeleteEventRequest {
    pub id: Option<String>,
}

#[allow(non_snake_case)]
pub async fn calendar_list_public(
    db: Extension<DatabaseConnection>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let models = cal_calendar::Entity::find()
        .filter(
            cal_calendar::Column::IsPublic
                .eq(true)
                .and(cal_calendar::Column::Status.eq("OPEN")),
        )
        .filter(sea_orm::sea_query::Expr::cust("deleted_at IS NULL"))
        .order_by_desc(cal_calendar::Column::CreateTime)
        .limit(CALENDAR_LIST_LIMIT as u64)
        .all(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = models
        .iter()
        .map(|m| {
            let mut map = serde_json::Map::new();
            map.insert("id".to_string(), Value::String(m.id.clone()));
            map.insert("name".to_string(), Value::String(m.name.clone()));
            map.insert("type".to_string(), Value::String(m.type_.clone()));
            map.insert("target".to_string(), Value::String(m.target.clone()));
            map.insert("color".to_string(), Value::String(m.color.clone()));
            if let Some(val) = option_to_json(m.description.clone().map(Value::String)) {
                map.insert("description".to_string(), val);
            }
            map.insert("createor".to_string(), Value::String(m.createor.clone()));
            map.insert("isPublic".to_string(), Value::Bool(m.is_public));
            map.insert("status".to_string(), Value::String(m.status.clone()));
            Value::Object(map)
        })
        .collect();

    Ok(Json(ActionResult::success(
        serde_json::to_value(DataListRow {
            count: data.len(),
            data,
        })
        .expect("DataListRow 必须可序列化"),
    )))
}

#[allow(non_snake_case)]
pub async fn calendar_list_my(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    // 复用既有读归属谓词（本人 OR target 共享 OR 管理员 OR 公开），占位符从 $2 归一到 $1。
    let predicate = CALENDAR_READ_PREDICATE("$2").replace("$2", "$1");
    let sql = format!(
        "SELECT id, name, type AS type_, target, color, description, createor, is_public, status \
         FROM x_cal_calendar \
         WHERE status = 'OPEN' AND deleted_at IS NULL AND {predicate} \
         ORDER BY create_time DESC LIMIT {CALENDAR_LIST_LIMIT}"
    );
    let rows =
        db.0.query_all_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            &sql,
            vec![actor.into()],
        ))
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let mut my_calendars = Vec::new();
    let mut unit_calendars = Vec::new();

    for m in rows.iter() {
        let mut map = serde_json::Map::new();
        map.insert(
            "id".to_string(),
            Value::String(m.try_get::<String>("", "id").unwrap_or_default()),
        );
        map.insert(
            "name".to_string(),
            Value::String(m.try_get::<String>("", "name").unwrap_or_default()),
        );
        map.insert(
            "type".to_string(),
            Value::String(m.try_get::<String>("", "type_").unwrap_or_default()),
        );
        map.insert(
            "target".to_string(),
            Value::String(m.try_get::<String>("", "target").unwrap_or_default()),
        );
        map.insert(
            "color".to_string(),
            Value::String(m.try_get::<String>("", "color").unwrap_or_default()),
        );
        if let Some(val) = option_to_json(
            m.try_get::<Option<String>>("", "description")
                .unwrap_or(None)
                .map(Value::String),
        ) {
            map.insert("description".to_string(), val);
        }
        map.insert(
            "createor".to_string(),
            Value::String(m.try_get::<String>("", "createor").unwrap_or_default()),
        );
        map.insert(
            "isPublic".to_string(),
            Value::Bool(m.try_get::<bool>("", "is_public").unwrap_or(false)),
        );
        map.insert(
            "status".to_string(),
            Value::String(m.try_get::<String>("", "status").unwrap_or_default()),
        );
        let item = Value::Object(map);
        let type_ = m.try_get::<String>("", "type_").unwrap_or_default();

        if type_.eq_ignore_ascii_case("UNIT") {
            unit_calendars.push(item);
        } else {
            my_calendars.push(item);
        }
    }

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("myCalendars".to_string(), Value::Array(my_calendars)),
            ("unitCalendars".to_string(), Value::Array(unit_calendars)),
            (
                "followCalendars".to_string(),
                Value::Array(Vec::<Value>::new()),
            ),
        ]),
    ))))
}

// 安全审计（读 IDOR 批次 2）：日历读归属「本人 OR 管理员」，is_public 视为已公开发布。
// t159：与 SQL 版对齐，target 指向本人也算共享可见。归属谓词直接进 SQL 的 WHERE，先授权后取数。
#[allow(non_snake_case)]
pub(crate) fn CALENDAR_READ_PREDICATE(actor_ph: &str) -> String {
    format!(
        "(is_public OR createor = {actor_ph} OR target = {actor_ph} OR EXISTS(\
         SELECT 1 FROM auth_person p \
           JOIN auth_person_role pr ON pr.person_id = p.id \
           JOIN auth_role r ON r.id = pr.role_id \
          WHERE {} \
            AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false))",
        shared::identity::caller_id_is("p", actor_ph)
    )
}

#[allow(non_snake_case)]
pub async fn calendar_get(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t159（O1/O2）：统一走访问门——公开日历匿名可读；缺失/关闭/软删/私有非属主统一 404。
    let sess = session.as_ref().map(|Extension(s)| s);
    require_calendar_access(&db.0, sess, &id, CalendarAccess::Read).await?;

    let row = db
        .0
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT id, name, type AS type_, target, color, description, createor, is_public, status \
             FROM x_cal_calendar WHERE id = $1 AND status = 'OPEN' AND deleted_at IS NULL",
            vec![id.clone().into()],
        ))
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        // helper 已判定可见；此处仅防并发删除。
        return Err(AppError::NotFound);
    };

    let mut map = serde_json::Map::new();
    map.insert(
        "id".to_string(),
        Value::String(row.try_get::<String>("", "id").unwrap_or_default()),
    );
    map.insert(
        "name".to_string(),
        Value::String(row.try_get::<String>("", "name").unwrap_or_default()),
    );
    map.insert(
        "type".to_string(),
        Value::String(row.try_get::<String>("", "type_").unwrap_or_default()),
    );
    map.insert(
        "target".to_string(),
        Value::String(row.try_get::<String>("", "target").unwrap_or_default()),
    );
    map.insert(
        "color".to_string(),
        Value::String(row.try_get::<String>("", "color").unwrap_or_default()),
    );
    if let Some(val) = option_to_json(
        row.try_get::<Option<String>>("", "description")
            .unwrap_or(None)
            .map(Value::String),
    ) {
        map.insert("description".to_string(), val);
    }
    map.insert(
        "createor".to_string(),
        Value::String(row.try_get::<String>("", "createor").unwrap_or_default()),
    );
    map.insert(
        "isPublic".to_string(),
        Value::Bool(row.try_get::<bool>("", "is_public").unwrap_or(false)),
    );
    map.insert(
        "status".to_string(),
        Value::String(row.try_get::<String>("", "status").unwrap_or_default()),
    );
    Ok(Json(ActionResult::success(Value::Object(map))))
}

#[allow(non_snake_case)]
pub async fn calendar_create(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
    AxumJson(req): AxumJson<CreateCalendarRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let name = req
        .name
        .ok_or_else(|| AppError::BadRequest("name is required".to_string()))?;
    let calendar_type = req
        .calendar_type
        .ok_or_else(|| AppError::BadRequest("type is required".to_string()))?;
    let target = req.target.unwrap_or_else(|| "person".to_string());
    // t159（O5/L3）：target 是共享归属，非 admin 只能指向本人/"person"，防伪造。
    authorize_calendar_target(&db.0, &actor, &target).await?;
    let color = req.color.unwrap_or_else(|| "#1462be".to_string());
    let description = req.description;
    let source = req.source;
    let is_public = req.is_public.unwrap_or(false);

    let id = uuid::Uuid::new_v4().to_string();
    let now = Utc::now().naive_utc();

    let active_model = cal_calendar::ActiveModel {
        id: Set(id.clone()),
        name: Set(name.clone()),
        type_: Set(calendar_type.clone()),
        target: Set(target.clone()),
        color: Set(color.clone()),
        description: Set(description.clone()),
        source: Set(source.clone()),
        createor: Set(actor),
        is_public: Set(is_public),
        status: Set("OPEN".to_string()),
        create_time: Set(Some(now)),
    };

    let m = active_model
        .insert(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let mut map = serde_json::Map::new();
    map.insert("id".to_string(), Value::String(m.id.clone()));
    map.insert("name".to_string(), Value::String(m.name.clone()));
    map.insert("type".to_string(), Value::String(m.type_.clone()));
    map.insert("target".to_string(), Value::String(m.target.clone()));
    map.insert("color".to_string(), Value::String(m.color.clone()));
    if let Some(val) = option_to_json(m.description.clone().map(Value::String)) {
        map.insert("description".to_string(), val);
    }
    if let Some(val) = option_to_json(m.source.clone().map(Value::String)) {
        map.insert("source".to_string(), val);
    }
    map.insert("createor".to_string(), Value::String(m.createor.clone()));
    map.insert("isPublic".to_string(), Value::Bool(m.is_public));
    map.insert("status".to_string(), Value::String(m.status.clone()));
    let data = Value::Object(map);

    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn calendar_update(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
    AxumJson(req): AxumJson<UpdateCalendarRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let actor = sess.person_unique.clone();
    let id = req
        .id
        .ok_or_else(|| AppError::BadRequest("id is required".to_string()))?;

    // t159：统一 Write 门（公开日历非属主 403，私有非属主/缺失 404）。
    require_calendar_access(&db.0, Some(&sess), &id, CalendarAccess::Write).await?;

    let existing = cal_calendar::Entity::find_by_id(&id)
        .filter(cal_calendar::Column::Status.eq("OPEN"))
        .one(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let m = existing.ok_or_else(|| AppError::NotFound)?;
    require_owner(&db.0, &m.createor, &actor).await?;

    let name = req.name.unwrap_or(m.name);
    let calendar_type = req.calendar_type.unwrap_or(m.type_);
    let target = match req.target {
        Some(t) => {
            authorize_calendar_target(&db.0, &actor, &t).await?;
            t
        }
        None => m.target,
    };
    let color = req.color.unwrap_or(m.color);
    let description = req.description.or(m.description);
    let is_public = req.is_public.unwrap_or(m.is_public);

    let active_model = cal_calendar::ActiveModel {
        id: Set(id.clone()),
        name: Set(name),
        type_: Set(calendar_type),
        target: Set(target),
        color: Set(color),
        description: Set(description.clone()),
        source: Set(m.source.clone()),
        createor: Set(m.createor.clone()),
        is_public: Set(is_public),
        status: Set(m.status.clone()),
        create_time: Set(m.create_time),
    };

    let updated = active_model
        .update(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let mut map = serde_json::Map::new();
    map.insert("id".to_string(), Value::String(id));
    map.insert("name".to_string(), Value::String(updated.name.clone()));
    map.insert("type".to_string(), Value::String(updated.type_.clone()));
    map.insert("target".to_string(), Value::String(updated.target.clone()));
    map.insert("color".to_string(), Value::String(updated.color.clone()));
    if let Some(val) = option_to_json(updated.description.clone().map(Value::String)) {
        map.insert("description".to_string(), val);
    }
    if let Some(val) = option_to_json(updated.source.clone().map(Value::String)) {
        map.insert("source".to_string(), val);
    }
    map.insert(
        "createor".to_string(),
        Value::String(updated.createor.clone()),
    );
    map.insert("isPublic".to_string(), Value::Bool(updated.is_public));
    map.insert("status".to_string(), Value::String(updated.status.clone()));
    let data = Value::Object(map);

    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn calendar_remove(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
    AxumJson(req): AxumJson<DeleteCalendarRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let id = req
        .id
        .ok_or_else(|| AppError::BadRequest("id is required".to_string()))?;

    // t159：与 update 同口径的 Write 门。
    require_calendar_access(&db.0, Some(&sess), &id, CalendarAccess::Write).await?;

    let existing = cal_calendar::Entity::find_by_id(&id)
        .filter(cal_calendar::Column::Status.eq("OPEN"))
        .one(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let m = existing.ok_or_else(|| AppError::NotFound)?;

    let active_model = cal_calendar::ActiveModel {
        id: Set(m.id.clone()),
        name: Set(m.name.clone()),
        type_: Set(m.type_.clone()),
        target: Set(m.target.clone()),
        color: Set(m.color.clone()),
        description: Set(m.description.clone()),
        source: Set(m.source.clone()),
        createor: Set(m.createor.clone()),
        is_public: Set(m.is_public),
        status: Set("CLOSED".to_string()),
        create_time: Set(m.create_time),
    };

    let _updated = active_model
        .update(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(id)),
        ("name".to_string(), Value::String(m.name.clone())),
        ("type".to_string(), Value::String(m.type_.clone())),
        ("target".to_string(), Value::String(m.target.clone())),
        ("color".to_string(), Value::String(m.color.clone())),
        ("status".to_string(), Value::String("CLOSED".to_string())),
    ]));

    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn event_create(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
    AxumJson(req): AxumJson<CreateEventRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let actor = sess.person_unique.clone();
    let calendar_id = req
        .calendar_id
        .ok_or_else(|| AppError::BadRequest("calendarId is required".to_string()))?;
    // t159（M1）：事件写入前先过目标日历的 Write 门（公开日历也仅属主/admin 可写）。
    require_calendar_access(&db.0, Some(&sess), &calendar_id, CalendarAccess::Write).await?;
    let title = req
        .title
        .ok_or_else(|| AppError::BadRequest("title is required".to_string()))?;
    let content = req.content;
    let location = req.location;
    let start_time_str = req
        .start_time
        .ok_or_else(|| AppError::BadRequest("\"startTime\" is required".to_string()))?;
    let end_time_str = req
        .end_time
        .ok_or_else(|| AppError::BadRequest("\"endTime\" is required".to_string()))?;
    let all_day = req.all_day.unwrap_or(false);
    // t159：visibility 白名单（PUBLIC/PRIVATE），非法值 400。
    let visibility = normalize_visibility(req.visibility.as_deref())?;

    let id = uuid::Uuid::new_v4().to_string();

    let start_time: chrono::NaiveDateTime = start_time_str
        .parse()
        .map_err(|_| AppError::BadRequest("invalid \"startTime\"".to_string()))?;
    let end_time: chrono::NaiveDateTime = end_time_str
        .parse()
        .map_err(|_| AppError::BadRequest("invalid \"endTime\"".to_string()))?;

    let active_model = cal_event::ActiveModel {
        id: Set(id.clone()),
        calendar_id: Set(calendar_id.clone()),
        title: Set(title.clone()),
        content: Set(content.clone()),
        location: Set(location.clone()),
        start_time: Set(start_time),
        end_time: Set(end_time),
        all_day: Set(all_day),
        visibility: Set(visibility.clone()),
        status: Set("OPEN".to_string()),
        createor: Set(actor),
        create_time: Set(Some(Utc::now().naive_utc())),
    };

    let m = active_model
        .insert(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let mut map = serde_json::Map::new();
    map.insert("id".to_string(), Value::String(m.id.clone()));
    map.insert(
        "calendarId".to_string(),
        Value::String(m.calendar_id.clone()),
    );
    map.insert("title".to_string(), Value::String(m.title.clone()));
    if let Some(val) = option_to_json(m.content.clone().map(Value::String)) {
        map.insert("content".to_string(), val);
    }
    if let Some(val) = option_to_json(m.location.clone().map(Value::String)) {
        map.insert("location".to_string(), val);
    }
    map.insert(
        "startTime".to_string(),
        Value::String(m.start_time.to_string()),
    );
    map.insert("endTime".to_string(), Value::String(m.end_time.to_string()));
    map.insert("allDay".to_string(), Value::Bool(m.all_day));
    map.insert(
        "visibility".to_string(),
        Value::String(m.visibility.clone()),
    );
    map.insert("status".to_string(), Value::String(m.status.clone()));
    map.insert("createor".to_string(), Value::String(m.createor.clone()));
    let data = Value::Object(map);

    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn event_update(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
    AxumJson(req): AxumJson<UpdateEventRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let actor = sess.person_unique.clone();
    let id = req
        .id
        .ok_or_else(|| AppError::BadRequest("id is required".to_string()))?;

    let existing = cal_event::Entity::find_by_id(&id)
        .filter(cal_event::Column::Status.eq("OPEN"))
        .one(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let m = existing.ok_or_else(|| AppError::NotFound)?;
    // t159：先对事件所属日历做 Write 门，再校验事件自身属主（同 t155 API 版）。
    require_calendar_access(&db.0, Some(&sess), &m.calendar_id, CalendarAccess::Write).await?;
    require_owner(&db.0, &m.createor, &actor).await?;

    let title = req.title.unwrap_or(m.title);
    let content = req.content.or(m.content);
    let location = req.location.or(m.location);
    // t159：未提供时直接沿用库中时间，避免 NaiveDateTime → String → parse 往返失败。
    let start_time = match req.start_time {
        Some(raw) => raw
            .parse()
            .map_err(|_| AppError::BadRequest("invalid \"startTime\"".to_string()))?,
        None => m.start_time,
    };
    let end_time = match req.end_time {
        Some(raw) => raw
            .parse()
            .map_err(|_| AppError::BadRequest("invalid \"endTime\"".to_string()))?,
        None => m.end_time,
    };
    let all_day = req.all_day.unwrap_or(m.all_day);
    // t159（L4）：visibility/status 白名单，且写入前统一大写。
    let visibility = match req.visibility {
        Some(raw) => normalize_visibility(Some(&raw))?,
        None => m.visibility,
    };
    let status = match normalize_status(req.status.as_deref())? {
        Some(v) => v,
        None => m.status,
    };

    let active_model = cal_event::ActiveModel {
        id: Set(id.clone()),
        calendar_id: Set(m.calendar_id.clone()),
        title: Set(title),
        content: Set(content.clone()),
        location: Set(location.clone()),
        start_time: Set(start_time),
        end_time: Set(end_time),
        all_day: Set(all_day),
        visibility: Set(visibility.clone()),
        status: Set(status.clone()),
        createor: Set(m.createor.clone()),
        create_time: Set(m.create_time),
    };

    let updated = active_model
        .update(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let mut map = serde_json::Map::new();
    map.insert("id".to_string(), Value::String(id));
    map.insert(
        "calendarId".to_string(),
        Value::String(updated.calendar_id.clone()),
    );
    map.insert("title".to_string(), Value::String(updated.title.clone()));
    if let Some(val) = option_to_json(updated.content.clone().map(Value::String)) {
        map.insert("content".to_string(), val);
    }
    if let Some(val) = option_to_json(updated.location.clone().map(Value::String)) {
        map.insert("location".to_string(), val);
    }
    map.insert(
        "startTime".to_string(),
        Value::String(updated.start_time.to_string()),
    );
    map.insert(
        "endTime".to_string(),
        Value::String(updated.end_time.to_string()),
    );
    map.insert("allDay".to_string(), Value::Bool(updated.all_day));
    map.insert(
        "visibility".to_string(),
        Value::String(updated.visibility.clone()),
    );
    map.insert("status".to_string(), Value::String(updated.status.clone()));
    map.insert(
        "createor".to_string(),
        Value::String(updated.createor.clone()),
    );
    let data = Value::Object(map);

    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn event_remove(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
    AxumJson(req): AxumJson<DeleteEventRequest>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = require_session(session)?;
    let actor = sess.person_unique.clone();
    let id = req
        .id
        .ok_or_else(|| AppError::BadRequest("id is required".to_string()))?;

    let existing = cal_event::Entity::find_by_id(&id)
        .filter(cal_event::Column::Status.eq("OPEN"))
        .one(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let m = existing.ok_or_else(|| AppError::NotFound)?;
    // t159：与 event_update 同口径（日历 Write 门 + 事件属主门）。
    require_calendar_access(&db.0, Some(&sess), &m.calendar_id, CalendarAccess::Write).await?;
    require_owner(&db.0, &m.createor, &actor).await?;

    let active_model = cal_event::ActiveModel {
        id: Set(m.id.clone()),
        calendar_id: Set(m.calendar_id.clone()),
        title: Set(m.title.clone()),
        content: Set(m.content.clone()),
        location: Set(m.location.clone()),
        start_time: Set(m.start_time),
        end_time: Set(m.end_time),
        all_day: Set(m.all_day),
        visibility: Set(m.visibility.clone()),
        status: Set("CLOSED".to_string()),
        createor: Set(m.createor.clone()),
        create_time: Set(m.create_time),
    };

    let _updated = active_model
        .update(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(id)),
        ("title".to_string(), Value::String(m.title.clone())),
        ("status".to_string(), Value::String("CLOSED".to_string())),
    ]));

    Ok(Json(ActionResult::success(data)))
}

#[allow(non_snake_case)]
pub async fn event_list_by_calendar(
    db: Extension<DatabaseConnection>,
    session: Option<Extension<shared::session::Session>>,
    Path(calendar_id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t159（M2/M3）：统一 Read 门（缺失/关闭/私有非属主 404，公开匿名可读）；
    // 管理权（属主/admin）可看全部事件，其余人只看 PUBLIC 与自己创建的 PRIVATE 事件。
    let sess = session.as_ref().map(|Extension(s)| s);
    require_calendar_access(&db.0, sess, &calendar_id, CalendarAccess::Read).await?;
    let can_manage = require_calendar_access(&db.0, sess, &calendar_id, CalendarAccess::Write)
        .await
        .is_ok();
    let actor = sess.map(|s| s.person_unique.clone());

    let mut query = cal_event::Entity::find().filter(
        cal_event::Column::CalendarId
            .eq(&calendar_id)
            .and(cal_event::Column::Status.eq("OPEN")),
    );
    if !can_manage {
        let mut visible = Condition::any()
            .add(cal_event::Column::Visibility.is_null())
            .add(cal_event::Column::Visibility.ne("PRIVATE"));
        if let Some(actor) = &actor {
            visible = visible.add(cal_event::Column::Createor.eq(actor.clone()));
        }
        query = query.filter(visible);
    }

    // t159（O6）：分页上限共用常量；total 与可见性过滤同谓词，count 只算总数。
    let total: i64 =
        db.0.query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT COUNT(*)::bigint AS total FROM x_cal_event \
              WHERE calendar_id = $1 AND status = 'OPEN' \
              AND ($2 OR COALESCE(visibility, 'PUBLIC') <> 'PRIVATE' OR createor = $3)",
            vec![
                calendar_id.clone().into(),
                can_manage.into(),
                actor.clone().into(),
            ],
        ))
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .map(|r| r.try_get::<i64>("", "total").unwrap_or(0))
        .unwrap_or(0);

    let models = query
        .order_by_asc(cal_event::Column::StartTime)
        .limit(CALENDAR_EVENT_PAGE_MAX as u64)
        .all(&db.0)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = models
        .iter()
        .map(|m| {
            let mut map = serde_json::Map::new();
            map.insert("id".to_string(), Value::String(m.id.clone()));
            map.insert(
                "calendarId".to_string(),
                Value::String(m.calendar_id.clone()),
            );
            map.insert("title".to_string(), Value::String(m.title.clone()));
            if let Some(val) = option_to_json(m.content.clone().map(Value::String)) {
                map.insert("content".to_string(), val);
            }
            if let Some(val) = option_to_json(m.location.clone().map(Value::String)) {
                map.insert("location".to_string(), val);
            }
            map.insert(
                "startTime".to_string(),
                Value::String(m.start_time.to_string()),
            );
            map.insert("endTime".to_string(), Value::String(m.end_time.to_string()));
            map.insert("allDay".to_string(), Value::Bool(m.all_day));
            map.insert(
                "visibility".to_string(),
                Value::String(m.visibility.clone()),
            );
            map.insert("status".to_string(), Value::String(m.status.clone()));
            map.insert("createor".to_string(), Value::String(m.createor.clone()));
            Value::Object(map)
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            (
                "count".to_string(),
                Value::Number(serde_json::Number::from(data.len() as i64)),
            ),
            (
                "total".to_string(),
                Value::Number(serde_json::Number::from(total)),
            ),
            ("calendarId".to_string(), Value::String(calendar_id)),
            ("data".to_string(), Value::Array(data)),
        ]),
    ))))
}

pub fn calendar_core_entity_router(db: DatabaseConnection) -> Router {
    Router::new()
        .route(
            "/calendar/core/entity/calendar/list/public",
            get(calendar_list_public),
        )
        .route(
            "/calendar/core/entity/calendar/list/my",
            get(calendar_list_my),
        )
        .route("/calendar/core/entity/calendar/{id}", get(calendar_get))
        .route(
            "/calendar/core/entity/calendar/create",
            post(calendar_create),
        )
        .route(
            "/calendar/core/entity/calendar/update",
            post(calendar_update),
        )
        .route(
            "/calendar/core/entity/calendar/remove",
            post(calendar_remove),
        )
        .route("/calendar/core/entity/event/create", post(event_create))
        .route("/calendar/core/entity/event/update", post(event_update))
        .route("/calendar/core/entity/event/remove", post(event_remove))
        .route(
            "/calendar/core/entity/event/list/{calendarId}",
            get(event_list_by_calendar),
        )
        .layer(Extension(db))
}

#[cfg(test)]
mod security_gate_tests_b70;
#[cfg(test)]
mod security_gate_tests_t159;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

pub fn router(db: DatabaseConnection) -> axum::Router {
    crate::calendar_core_entity_router(db)
}
