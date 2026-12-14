// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! queryview 运行时端点（u4）。
//!
//! 补齐前端 queryViewApi（desktop packages/apis/src/index.ts）与 mobile
//! queryviewApi（src/services/index.ts）消费、但后端缺失的 /queryview/* 路径。
//! 既有 POST /queryview/search 与 GET /queryview/flag/{view_flag}/definition/{query_flag}
//! 仍由 lib.rs 的 queryview_* 处理器提供，本模块只加新路径。
//!
//! 门禁口径（与 processplatform_assemble_surface 的 u4_require_* 同构）：
//! - 会话：每个端点先过 [`u4_require_session`]，未登录 → 401；不绕过全局
//!   auth 中间件，只在其后收口；
//! - 归属：视图/语句/统计/表格/导入模型按 `creator` 归属，本人或 admin 可读
//!   （[`u4_require_owner`]），行不存在 → 404，存在但越权 → 403；无归属
//!   （系统/公共行）只允许 admin；
//! - 参数：flag/id 走 [`u4_segment`]（非空、≤255、无控制字符），分页复用
//!   `shared::response::page_window`（size 1..=200，越界 400），错误一律
//!   `AppError` 信封。
//!
//! 说明：本仓没有实体数据引擎（x_query_item / 实体数据映射），execute
//! 端点返回视图运行时定义（content/bundle/excel 为 JSON 时解析后返回），
//! 不伪造查询结果行。

use axum::{
    Json,
    extract::{Extension, Path},
};
use deadpool_postgres::{
    Pool,
    tokio_postgres::{Row, types::ToSql},
};
use serde_json::{Map, Value};
use shared::{
    error::AppError,
    response::{ActionResult, page_window, row_to_json},
    session::Session,
};

/// 列表端点单次返回上限（与 shared::response::MAX_PAGE_SIZE 对齐）。
const U4_MAX_LIST: i64 = 200;

/// 会话门：未登录 → 401。
pub(crate) fn u4_require_session(session: Option<Extension<Session>>) -> Result<Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

/// 路径段参数校验：非空、≤255 字符、无控制字符。
pub(crate) fn u4_segment(value: &str, name: &str) -> Result<String, AppError> {
    let v = value.trim();
    if v.is_empty() {
        return Err(AppError::BadRequest(format!("{name} is required")));
    }
    if v.chars().count() > 255 {
        return Err(AppError::BadRequest(format!(
            "{name} is too long (max 255)"
        )));
    }
    if v.chars().any(char::is_control) {
        return Err(AppError::BadRequest(format!(
            "{name} contains invalid characters"
        )));
    }
    Ok(v.to_string())
}

/// 请求体必须是 JSON 对象。
pub(crate) fn u4_body_object(body: Value) -> Result<Map<String, Value>, AppError> {
    match body {
        Value::Object(map) => Ok(map),
        _ => Err(AppError::BadRequest(
            "request body must be a JSON object".into(),
        )),
    }
}

/// 可选字符串字段：缺省/null → None，字符串 → 段校验，其它类型 → 400。
pub(crate) fn u4_body_opt_str(
    body: &Map<String, Value>,
    key: &str,
) -> Result<Option<String>, AppError> {
    match body.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(u4_segment(s, key)?)),
        Some(_) => Err(AppError::BadRequest(format!("{key} must be a string"))),
    }
}

/// 可选整数字段：缺省/null → None，整数 → Some，其它类型 → 400。
pub(crate) fn u4_body_opt_i64(
    body: &Map<String, Value>,
    key: &str,
) -> Result<Option<i64>, AppError> {
    match body.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_i64()
            .map(Some)
            .ok_or_else(|| AppError::BadRequest(format!("{key} must be an integer"))),
    }
}

/// 管理员门：无库时 is_admin fail-closed → 403。
async fn u4_require_admin(pool: &Pool, session: &Session) -> Result<(), AppError> {
    if shared::middleware::is_admin(pool, &session.person_unique).await {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// 归属门：行有归属 → 本人或 admin；无归属（系统/公共行）→ 仅 admin。
pub(crate) async fn u4_require_owner(
    pool: &Pool,
    session: &Session,
    owner: Option<&str>,
) -> Result<(), AppError> {
    match owner.map(str::trim).filter(|o| !o.is_empty()) {
        Some(owner) => shared::middleware::require_owner(pool, session, owner).await,
        None => u4_require_admin(pool, session).await,
    }
}

/// 载入一行（deleted_at IS NULL）并做归属门禁：不存在 → 404，越权 → 403。
/// SQL 必须选出 `creator` 列。
async fn u4_require_gated_row(
    pool: &Pool,
    session: &Session,
    sql: &str,
    params: &[&(dyn ToSql + Sync)],
) -> Result<Row, AppError> {
    let row = {
        let client = shared::db::acquire(pool).await?;
        client
            .query_opt(sql, params)
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    }
    .ok_or(AppError::NotFound)?;
    let creator: Option<String> = row.get("creator");
    u4_require_owner(pool, session, creator.as_deref()).await?;
    Ok(row)
}

/// 行 → JSON；content/data/bundle/excel 等 TEXT 列是合法 JSON 时解析后返回。
fn u4_row_payload(row: &Row) -> Value {
    let mut map = match row_to_json(row) {
        Value::Object(map) => map,
        other => return other,
    };
    for key in [
        "content",
        "data",
        "bundle",
        "bundle_data",
        "bundle_data_v2",
        "excel_data",
    ] {
        if let Some(Value::String(raw)) = map.get(key).cloned() {
            if let Ok(parsed) = serde_json::from_str::<Value>(&raw) {
                map.insert(key.to_string(), parsed);
            }
        }
    }
    Value::Object(map)
}

fn u4_rows(rows: &[Row]) -> Vec<Value> {
    rows.iter().map(row_to_json).collect()
}

fn u4_list(data: Vec<Value>) -> Json<ActionResult<Value>> {
    let count = data.len() as i64;
    Json(ActionResult::legacy_success(Value::Array(data), count, 0))
}

fn u4_opt_json(raw: Option<String>) -> Value {
    match raw {
        Some(s) => serde_json::from_str::<Value>(&s).unwrap_or(Value::String(s)),
        None => Value::Null,
    }
}

fn u4_text(row: &Row, column: &str) -> Value {
    row.get::<_, Option<String>>(column)
        .map(Value::String)
        .unwrap_or(Value::Null)
}

fn u4_bundle_payload(row: &Row) -> Value {
    let bundle_v2: Option<String> = row.get("bundle_data_v2");
    let bundle_v1: Option<String> = row.get("bundle_data");
    Value::Object(Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        ("name".to_string(), u4_text(row, "name")),
        ("viewFlag".to_string(), u4_text(row, "view_flag")),
        ("queryFlag".to_string(), u4_text(row, "query_flag")),
        ("bundle".to_string(), u4_opt_json(bundle_v2.or(bundle_v1))),
    ]))
}

// ────────────────────────────────────────────────────────────────────────
// 视图族
// ────────────────────────────────────────────────────────────────────────

/// GET /queryview/list
pub async fn queryview_list(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let rows = client
        .query(
            "SELECT id, name, query_type, view_flag, query_flag, creator, create_time, update_time \
             FROM x_query_view \
             WHERE deleted_at IS NULL \
               AND ($1::boolean OR creator = $2::text OR creator IS NULL OR creator = '') \
             ORDER BY create_time DESC NULLS LAST \
             LIMIT $3::bigint",
            &[&admin, &session.person_unique, &U4_MAX_LIST],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(u4_list(u4_rows(&rows)))
}

/// GET /queryview/list/{queryFlag}
pub async fn queryview_list_by_query_flag(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(query_flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let query_flag = u4_segment(&query_flag, "queryFlag")?;
    let client = shared::db::acquire(&pool).await?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let rows = client
        .query(
            "SELECT id, name, query_type, view_flag, query_flag, creator, create_time, update_time \
             FROM x_query_view \
             WHERE deleted_at IS NULL AND query_flag = $3::text \
               AND ($1::boolean OR creator = $2::text OR creator IS NULL OR creator = '') \
             ORDER BY create_time DESC NULLS LAST \
             LIMIT $4::bigint",
            &[&admin, &session.person_unique, &query_flag, &U4_MAX_LIST],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(u4_list(u4_rows(&rows)))
}

/// GET /queryview/view/list/query/{queryFlag}（mobile browse.vue:47 传 'all'）
pub async fn queryview_view_list_by_query(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(query_flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let filter = if query_flag.trim().eq_ignore_ascii_case("all") {
        None
    } else {
        Some(u4_segment(&query_flag, "queryFlag")?)
    };
    let client = shared::db::acquire(&pool).await?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let rows = client
        .query(
            "SELECT id, name, query_type, view_flag, query_flag, creator, create_time, update_time \
             FROM x_query_view \
             WHERE deleted_at IS NULL AND ($3::text IS NULL OR query_flag = $3::text) \
               AND ($1::boolean OR creator = $2::text OR creator IS NULL OR creator = '') \
             ORDER BY create_time DESC NULLS LAST \
             LIMIT $4::bigint",
            &[&admin, &session.person_unique, &filter, &U4_MAX_LIST],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(u4_list(u4_rows(&rows)))
}

/// POST /queryview/view/list/paging/{page}/{size}
pub async fn queryview_view_list_paging(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path((page, size)): Path<(i64, i64)>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let (size, offset) = page_window(page, size)?;
    let body = match body {
        Some(Json(v)) => u4_body_object(v)?,
        None => Map::new(),
    };
    let name = u4_body_opt_str(&body, "name")?.map(|n| format!("%{n}%"));
    let query_flag = u4_body_opt_str(&body, "queryFlag")?;

    let client = shared::db::acquire(&pool).await?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) AS total FROM x_query_view \
             WHERE deleted_at IS NULL \
               AND ($1::boolean OR creator = $2::text OR creator IS NULL OR creator = '') \
               AND ($3::text IS NULL OR name ILIKE $3::text) \
               AND ($4::text IS NULL OR query_flag = $4::text)",
            &[&admin, &session.person_unique, &name, &query_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get("total");
    let rows = client
        .query(
            "SELECT id, name, query_type, view_flag, query_flag, creator, create_time, update_time \
             FROM x_query_view \
             WHERE deleted_at IS NULL \
               AND ($1::boolean OR creator = $2::text OR creator IS NULL OR creator = '') \
               AND ($3::text IS NULL OR name ILIKE $3::text) \
               AND ($4::text IS NULL OR query_flag = $4::text) \
             ORDER BY create_time DESC NULLS LAST \
             LIMIT $5::bigint OFFSET $6::bigint",
            &[
                &admin,
                &session.person_unique,
                &name,
                &query_flag,
                &size,
                &offset,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(u4_rows(&rows)),
        total,
        size,
    )))
}

/// GET /queryview/view/{id}
pub async fn queryview_view_detail(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let id = u4_segment(&id, "id")?;
    let row = u4_require_gated_row(
        &pool,
        &session,
        "SELECT * FROM x_query_view WHERE id = $1 AND deleted_at IS NULL",
        &[&id],
    )
    .await?;
    Ok(Json(ActionResult::success(u4_row_payload(&row))))
}

/// GET /queryview/flag/{viewFlag}
pub async fn queryview_flag_list(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(view_flag): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let view_flag = u4_segment(&view_flag, "viewFlag")?;
    let client = shared::db::acquire(&pool).await?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let rows = client
        .query(
            "SELECT id, name, query_type, view_flag, query_flag, creator, create_time, update_time \
             FROM x_query_view \
             WHERE view_flag = $1::text AND deleted_at IS NULL \
               AND ($2::boolean OR creator = $3::text OR creator IS NULL OR creator = '') \
             ORDER BY create_time DESC NULLS LAST \
             LIMIT $4::bigint",
            &[&view_flag, &admin, &session.person_unique, &U4_MAX_LIST],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(u4_list(u4_rows(&rows)))
}

// ────────────────────────────────────────────────────────────────────────
// 执行族：返回视图运行时定义（本仓无实体数据引擎，不伪造结果行）
// ────────────────────────────────────────────────────────────────────────

const U4_EXECUTE_BY_ID_SQL: &str = "SELECT * FROM x_query_view \
     WHERE id = $1 AND deleted_at IS NULL AND (view_flag = $2 OR view_flag IS NULL)";

const U4_VIEW_BY_FLAG_SQL: &str = "SELECT * FROM x_query_view \
     WHERE view_flag = $1 AND deleted_at IS NULL \
     ORDER BY create_time DESC NULLS LAST LIMIT 1";

/// GET /queryview/execute/{view}/{id}（mobile browse.vue:91，id 来自 viewList 行 id）
pub async fn queryview_execute(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path((view, id)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let view = u4_segment(&view, "view")?;
    let id = u4_segment(&id, "id")?;
    let row = u4_require_gated_row(&pool, &session, U4_EXECUTE_BY_ID_SQL, &[&id, &view]).await?;
    Ok(Json(ActionResult::success(u4_row_payload(&row))))
}

/// GET /queryview/execute/v2/{view}/{id}/{page}/{size}
pub async fn queryview_execute_v2(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path((view, id, page, size)): Path<(String, String, i64, i64)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let view = u4_segment(&view, "view")?;
    let id = u4_segment(&id, "id")?;
    let (size, _offset) = page_window(page, size)?;
    let row = u4_require_gated_row(&pool, &session, U4_EXECUTE_BY_ID_SQL, &[&id, &view]).await?;
    let mut payload = u4_row_payload(&row);
    if let Value::Object(map) = &mut payload {
        map.insert("page".to_string(), Value::from(page.max(1)));
        map.insert("size".to_string(), Value::from(size));
    }
    Ok(Json(ActionResult::success(payload)))
}

/// POST /queryview/execute/{view}
pub async fn queryview_execute_body(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(view): Path<String>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let view = u4_segment(&view, "view")?;
    let body = u4_body_object(body.0)?;
    let row = u4_require_gated_row(&pool, &session, U4_VIEW_BY_FLAG_SQL, &[&view]).await?;
    let data = Value::Object(Map::from_iter([
        ("view".to_string(), u4_row_payload(&row)),
        ("parameters".to_string(), Value::Object(body)),
    ]));
    Ok(Json(ActionResult::success(data)))
}

/// POST /queryview/execute/v2/{view}
pub async fn queryview_execute_v2_body(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(view): Path<String>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let view = u4_segment(&view, "view")?;
    let body = u4_body_object(body.0)?;
    let page = u4_body_opt_i64(&body, "page")?.unwrap_or(1);
    let size = u4_body_opt_i64(&body, "size")?.unwrap_or(20);
    let (size, _offset) = page_window(page, size)?;
    let row = u4_require_gated_row(&pool, &session, U4_VIEW_BY_FLAG_SQL, &[&view]).await?;
    let data = Value::Object(Map::from_iter([
        ("view".to_string(), u4_row_payload(&row)),
        ("parameters".to_string(), Value::Object(body)),
        ("page".to_string(), Value::from(page.max(1))),
        ("size".to_string(), Value::from(size)),
    ]));
    Ok(Json(ActionResult::success(data)))
}

// ────────────────────────────────────────────────────────────────────────
// bundle / excel 族
// ────────────────────────────────────────────────────────────────────────

/// GET /queryview/bundle/{view}/{id}
pub async fn queryview_bundle(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path((view, id)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let view = u4_segment(&view, "view")?;
    let id = u4_segment(&id, "id")?;
    let row = u4_require_gated_row(&pool, &session, U4_EXECUTE_BY_ID_SQL, &[&id, &view]).await?;
    Ok(Json(ActionResult::success(u4_bundle_payload(&row))))
}

/// GET /queryview/bundle/{view}
pub async fn queryview_bundle_latest(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(view): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let view = u4_segment(&view, "view")?;
    let row = u4_require_gated_row(&pool, &session, U4_VIEW_BY_FLAG_SQL, &[&view]).await?;
    Ok(Json(ActionResult::success(u4_bundle_payload(&row))))
}

/// POST /queryview/bundle/v2/{view}（desktop bundleV2(view, {})，body 可带 id）
pub async fn queryview_bundle_v2(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(view): Path<String>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let view = u4_segment(&view, "view")?;
    let body = u4_body_object(body.0)?;
    let id = u4_body_opt_str(&body, "id")?;
    let row = match id {
        Some(id) => {
            u4_require_gated_row(&pool, &session, U4_EXECUTE_BY_ID_SQL, &[&id, &view]).await?
        }
        None => u4_require_gated_row(&pool, &session, U4_VIEW_BY_FLAG_SQL, &[&view]).await?,
    };
    Ok(Json(ActionResult::success(u4_bundle_payload(&row))))
}

/// GET /queryview/excel/{view}
pub async fn queryview_excel(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(view): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let view = u4_segment(&view, "view")?;
    let row = u4_require_gated_row(&pool, &session, U4_VIEW_BY_FLAG_SQL, &[&view]).await?;
    let excel: Option<String> = row.get("excel_data");
    let data = Value::Object(Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        ("name".to_string(), u4_text(&row, "name")),
        ("viewFlag".to_string(), u4_text(&row, "view_flag")),
        ("queryFlag".to_string(), u4_text(&row, "query_flag")),
        ("excel".to_string(), u4_opt_json(excel)),
    ]));
    Ok(Json(ActionResult::success(data)))
}

// ────────────────────────────────────────────────────────────────────────
// 元数据族：stat / statement / table / importmodel
// ────────────────────────────────────────────────────────────────────────

/// 元数据表按 id 或 queryFlag 读取的公共实现。表名来自本文件内的常量，非用户输入。
async fn u4_metadata_query(
    pool: &Pool,
    session: &Session,
    table: &str,
    body: &Map<String, Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    if let Some(id) = u4_body_opt_str(body, "id")? {
        let sql = format!("SELECT * FROM {table} WHERE id = $1 AND deleted_at IS NULL");
        let row = u4_require_gated_row(pool, session, &sql, &[&id]).await?;
        return Ok(Json(ActionResult::success(u4_row_payload(&row))));
    }
    let query_flag = u4_body_opt_str(body, "queryFlag")?
        .ok_or_else(|| AppError::BadRequest("queryFlag or id is required".into()))?;
    let client = shared::db::acquire(pool).await?;
    let admin = shared::middleware::is_admin(pool, &session.person_unique).await;
    let sql = format!(
        "SELECT * FROM {table} \
         WHERE query_flag = $1::text AND deleted_at IS NULL \
           AND ($2::boolean OR creator = $3::text OR creator IS NULL OR creator = '') \
         ORDER BY create_time DESC NULLS LAST LIMIT $4::bigint"
    );
    let rows = client
        .query(
            &sql,
            &[&query_flag, &admin, &session.person_unique, &U4_MAX_LIST],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(u4_list(u4_rows(&rows)))
}

/// POST /queryview/stat
pub async fn queryview_stat(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let body = u4_body_object(body.0)?;
    u4_metadata_query(&pool, &session, "x_query_stat", &body).await
}

/// POST /queryview/statement
pub async fn queryview_statement(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    body: Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let body = u4_body_object(body.0)?;
    u4_metadata_query(&pool, &session, "x_query_statement", &body).await
}

/// POST /queryview/table/list/paging/{page}/{size}
pub async fn queryview_table_list(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path((page, size)): Path<(i64, i64)>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let (size, offset) = page_window(page, size)?;
    let body = match body {
        Some(Json(v)) => u4_body_object(v)?,
        None => Map::new(),
    };
    let query_flag = u4_body_opt_str(&body, "queryFlag")?;
    let client = shared::db::acquire(&pool).await?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) AS total FROM x_query_table \
             WHERE deleted_at IS NULL \
               AND ($1::boolean OR creator = $2::text OR creator IS NULL OR creator = '') \
               AND ($3::text IS NULL OR query_flag = $3::text)",
            &[&admin, &session.person_unique, &query_flag],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get("total");
    let rows = client
        .query(
            "SELECT * FROM x_query_table \
             WHERE deleted_at IS NULL \
               AND ($1::boolean OR creator = $2::text OR creator IS NULL OR creator = '') \
               AND ($3::text IS NULL OR query_flag = $3::text) \
             ORDER BY create_time DESC NULLS LAST \
             LIMIT $4::bigint OFFSET $5::bigint",
            &[&admin, &session.person_unique, &query_flag, &size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(u4_rows(&rows)),
        total,
        size,
    )))
}

/// GET /queryview/table/row/{flag}/{rowId}
pub async fn queryview_table_row(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path((flag, row_id)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let flag = u4_segment(&flag, "flag")?;
    let row_id = u4_segment(&row_id, "rowId")?;
    let table = u4_require_gated_row(
        &pool,
        &session,
        "SELECT * FROM x_query_table WHERE (table_flag = $1 OR id = $1) AND deleted_at IS NULL LIMIT 1",
        &[&flag],
    )
    .await?;
    let table_flag: Option<String> = table.get("table_flag");
    let table_flag = table_flag.unwrap_or(flag);
    let row = {
        let client = shared::db::acquire(&pool).await?;
        client
            .query_opt(
                "SELECT * FROM x_query_table_data \
                 WHERE table_flag = $1 AND id = $2 AND deleted_at IS NULL LIMIT 1",
                &[&table_flag, &row_id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
    }
    .ok_or(AppError::NotFound)?;
    Ok(Json(ActionResult::success(u4_row_payload(&row))))
}

/// POST /queryview/importmodel/list/{query}/{flag}
pub async fn queryview_import_model_list(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path((query, flag)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let query = u4_segment(&query, "query")?;
    let flag = u4_segment(&flag, "flag")?;
    let client = shared::db::acquire(&pool).await?;
    let admin = shared::middleware::is_admin(&pool, &session.person_unique).await;
    let rows = client
        .query(
            "SELECT * FROM x_query_import_model \
             WHERE query_flag = $1::text AND (flag = $2::text OR model_flag = $2::text) \
               AND deleted_at IS NULL \
               AND ($3::boolean OR creator = $4::text OR creator IS NULL OR creator = '') \
             ORDER BY create_time DESC NULLS LAST LIMIT $5::bigint",
            &[&query, &flag, &admin, &session.person_unique, &U4_MAX_LIST],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(u4_list(u4_rows(&rows)))
}
