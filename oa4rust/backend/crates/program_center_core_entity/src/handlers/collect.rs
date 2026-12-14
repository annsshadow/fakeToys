// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `/program/collect/*`：个人收藏列表、新建（幂等去重）与软删除。
//!
//! 路由归属：本 crate 的 5 个既有子 router 曾把 `/program/*` 让渡给
//! crates/program_center 而返回空 Router；该 crate 目前只是空骨架（无
//! Cargo.toml、不在 workspace 成员表），`/program/collect` 全工作区无实现，
//! 移动端收藏页（collect.vue）的删除按钮因此一直 404。这里补上列表与删除两个
//! 端点，路径与已让渡的 list 路径不重叠，不会触发 axum 重复注册 panic。
//!
//! 安全门顺序：会话（401）→ 参数校验（400）→ 行存在性（404）→ 归属（403）→
//! 软删除。归属谓词与 queryview/correlation 一致：admin 放行；person_id 或
//! creator_person 归一化后等于会话人；空归属仅 admin。

use axum::{
    Json, Router,
    extract::{Extension, Path},
    routing::{delete, get, post},
};
use deadpool_postgres::Pool;
use serde_json::{Map, Value};
use shared::{error::AppError, middleware::is_admin, response::ActionResult, session::Session};

/// 列表列：只取收藏页消费的字段，不把 x_program_collect 的全部历史列
/// （sequence、update_person……）暴露给前端。
const COLLECT_COLUMNS: &str =
    "id, person_id, title, url, creator_person, create_time, order_number";

pub fn _router(pool: Pool, _db: Option<sea_orm::DatabaseConnection>) -> Router {
    Router::new()
        .route("/program/collect", post(collect_create))
        .route("/program/collect/list", get(collect_list))
        .route("/program/collect/delete/{id}", delete(collect_delete))
        .layer(Extension(pool))
}

/// 会话门：未带会话一律 401（先于任何取库/取行）。
fn u4_require_session(session: Option<Extension<Session>>) -> Result<Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

/// 归属门：admin 放行；否则 person_id / creator_person 任一归一化等于会话人。
/// 空归属（NULL 或空串）仅 admin 可操作，fail-closed。
pub(crate) async fn u4_require_collect_owner(
    pool: &Pool,
    session: &Session,
    person_id: Option<&str>,
    creator_person: Option<&str>,
) -> Result<(), AppError> {
    if is_admin(pool, &session.person_unique).await {
        return Ok(());
    }
    let actor = session.person_unique.trim().to_lowercase();
    let owns = |owner: Option<&str>| {
        owner
            .map(|o| !o.trim().is_empty() && o.trim().to_lowercase() == actor)
            .unwrap_or(false)
    };
    if owns(person_id) || owns(creator_person) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn collect_row_json(row: &deadpool_postgres::tokio_postgres::Row) -> Value {
    let person_id = row.get::<_, Option<String>>("person_id");
    let creator_person = row.get::<_, Option<String>>("creator_person");
    // 移动端 mapCollectRows 按 personId | person_id 过滤本人收藏：两个键都给
    // 归属人（person_id 缺失时回退 creator_person），避免「服务端可见、客户端
    // 又过滤掉」的口径分叉。
    let owner = person_id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| creator_person.clone().filter(|s| !s.trim().is_empty()))
        .unwrap_or_default();
    Value::Object(Map::from_iter([
        ("id".to_string(), Value::String(row.get::<_, String>("id"))),
        (
            "title".to_string(),
            Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
        ),
        (
            "url".to_string(),
            Value::String(row.get::<_, Option<String>>("url").unwrap_or_default()),
        ),
        ("personId".to_string(), Value::String(owner.clone())),
        ("person_id".to_string(), Value::String(owner)),
        (
            "creatorPerson".to_string(),
            Value::String(creator_person.unwrap_or_default()),
        ),
        (
            "createTime".to_string(),
            Value::String(
                row.get::<_, Option<String>>("create_time")
                    .unwrap_or_default(),
            ),
        ),
        (
            "orderNumber".to_string(),
            row.get::<_, Option<i64>>("order_number")
                .map(Value::from)
                .unwrap_or(Value::Null),
        ),
    ]))
}

/// GET /program/collect/list：admin 看全部，其余仅本人（person_id 或
/// creator_person）。软删除行不返回。
pub async fn collect_list(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let admin = is_admin(&pool, &session.person_unique).await;
    let sql = format!(
        "SELECT {COLLECT_COLUMNS} FROM x_program_collect
          WHERE deleted_at IS NULL
            AND ($1::boolean OR person_id = $2::text OR creator_person = $2::text)
          ORDER BY order_number DESC NULLS LAST, create_time DESC"
    );
    let rows = client
        .query(&sql, &[&admin, &session.person_unique])
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let data: Vec<Value> = rows.iter().map(collect_row_json).collect();
    let count = data.len() as i64;
    Ok(Json(ActionResult::legacy_success(
        Value::Array(data),
        count,
        count,
    )))
}

/// DELETE /program/collect/delete/{id}：会话 → id 校验 → 行存在 → 归属 →
/// 软删除（deleted_at）。已删除的行按 404 处理，避免重复删除改变语义。
pub async fn collect_delete(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let id = id.trim().to_string();
    if id.is_empty() {
        return Err(AppError::BadRequest("id is required".to_string()));
    }
    if id.len() > 200 {
        return Err(AppError::BadRequest(
            "id must be at most 200 characters".to_string(),
        ));
    }
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT person_id, creator_person FROM x_program_collect
              WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    let person_id: Option<String> = row.get("person_id");
    let creator_person: Option<String> = row.get("creator_person");
    u4_require_collect_owner(
        &pool,
        &session,
        person_id.as_deref(),
        creator_person.as_deref(),
    )
    .await?;
    let deleted = client
        .execute(
            "UPDATE x_program_collect SET deleted_at = LOCALTIMESTAMP
              WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if deleted == 0 {
        // 归属门之后被并发删除：按不存在处理，不谎报成功。
        return Err(AppError::NotFound);
    }
    Ok(Json(ActionResult::legacy_success(
        Value::Object(Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("deleted".to_string(), Value::Bool(true)),
        ])),
        0,
        -1,
    )))
}

/// POST /program/collect：新建本人收藏。门禁顺序与会话口径同既有端点：
/// 会话（401）→ 参数校验（400）→ 落库。同一 person 对同一 url 的未删行已存在时
/// 不新建第二行，直接返回既有行并标 `created: false`（幂等去重）。
pub async fn collect_create(
    pool: Extension<Pool>,
    session: Option<Extension<Session>>,
    Json(body): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let session = u4_require_session(session)?;
    let title = body
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default()
        .to_string();
    let url = body
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default()
        .to_string();
    if title.is_empty() {
        return Err(AppError::BadRequest("title 不能为空".to_string()));
    }
    if url.is_empty() {
        return Err(AppError::BadRequest("url 不能为空".to_string()));
    }
    if title.chars().count() > 500 {
        return Err(AppError::BadRequest("title 最长 500 个字符".to_string()));
    }
    if url.chars().count() > 2000 {
        return Err(AppError::BadRequest("url 最长 2000 个字符".to_string()));
    }
    let client = shared::db::acquire(&pool).await?;
    let person = session.person_unique.clone();
    // 幂等：与列表的归属谓词同口径（person_id 或 creator_person 命中会话人）。
    let existing = client
        .query_opt(
            &format!(
                "SELECT {COLLECT_COLUMNS} FROM x_program_collect
                  WHERE deleted_at IS NULL AND (person_id = $1 OR creator_person = $1) AND url = $2
                  ORDER BY create_time DESC LIMIT 1"
            ),
            &[&person, &url],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    if let Some(row) = existing {
        let mut data = collect_row_json(&row);
        data["created"] = Value::Bool(false);
        return Ok(Json(ActionResult::legacy_success(data, 1, -1)));
    }
    let id = uuid::Uuid::new_v4().to_string();
    // x_program_collect 的时间列是 text：NOW() 必须显式转文本。order_number 取该
    // person 当前最大值 + 1（无行时为 1），保持列表的倒序口径。
    let row = client
        .query_one(
            &format!(
                "INSERT INTO x_program_collect
                   (id, person_id, title, url, creator, creator_person, create_time, update_time, order_number)
                 SELECT $1, $2, $3, $4, $2, $2, NOW()::text, NOW()::text,
                        COALESCE((SELECT MAX(order_number) FROM x_program_collect WHERE person_id = $2), 0) + 1
                 RETURNING {COLLECT_COLUMNS}"
            ),
            &[&id, &person, &title, &url],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let mut data = collect_row_json(&row);
    data["created"] = Value::Bool(true);
    Ok(Json(ActionResult::legacy_success(data, 1, -1)))
}
