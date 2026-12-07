// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::extract::{Extension, Path, Query};
use axum::Json;
use deadpool_postgres::Pool;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};

#[derive(Debug, Deserialize, Serialize, utoipa::ToSchema)]
pub struct SubjectSearchQuery {
    pub keyword: Option<String>,
}

#[utoipa::path(
    get,
    path = "/api/bbs/subject/top/{sectionId}",
    params(
        ("sectionId" = String, Path, description = "Section ID")
    ),
    responses(
        (status = 200, description = "Success", body = serde_json::Value),
        (status = 400, description = "Bad Request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal Server Error")
    ),
    tag = "bbs"
)]
pub async fn top(
    pool: Extension<Pool>,
    Path(section_id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            // O37-A：top 必须与 create/list 读同一张现役表 x_bbs_topic，
            // 并把裸 TIMESTAMP 转 text（007 的 TIMESTAMP 不能按 Option<String> 解码）。
            "SELECT id, title, author_id, create_time::text AS create_time, reply_count, view_count \
             FROM x_bbs_topic \
             WHERE section_id = $1 AND is_top = true AND disable = false AND deleted_at IS NULL \
             ORDER BY create_time DESC LIMIT 100",
            &[&section_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "authorId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("author_id")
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
                (
                    "replyCount".to_string(),
                    Value::Number(serde_json::Number::from(row.get::<_, i32>("reply_count"))),
                ),
                (
                    "viewCount".to_string(),
                    Value::Number(serde_json::Number::from(row.get::<_, i32>("view_count"))),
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

#[utoipa::path(
    get,
    path = "/api/bbs/subject/list/{sectionId}",
    params(
        ("sectionId" = String, Path, description = "Section ID")
    ),
    responses(
        (status = 200, description = "Success", body = serde_json::Value),
        (status = 400, description = "Bad Request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal Server Error")
    ),
    tag = "bbs"
)]
pub async fn list(
    pool: Extension<Pool>,
    Path(section_id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            // R303 BBS 版块筛选回显：create 已写 x_bbs_topic，list 必须读同一张现役表，
            // 否则按 section_id 筛选看不到新帖。字段映射对齐 u2 列表，响应键保持不变。
            "SELECT id, title, author_id, section_id, content, creator, forum_id, section_name, \
             subject_type, reply_count, view_count, is_top, is_cream, create_time::text \
             FROM x_bbs_topic \
             WHERE section_id = $1 AND deleted_at IS NULL \
             ORDER BY create_time DESC LIMIT 50",
            &[&section_id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "authorId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("author_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "sectionId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("section_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "replyCount".to_string(),
                    Value::Number(serde_json::Number::from(row.get::<_, i32>("reply_count"))),
                ),
                (
                    "viewCount".to_string(),
                    Value::Number(serde_json::Number::from(row.get::<_, i32>("view_count"))),
                ),
                ("isTop".to_string(), Value::Bool(row.get("is_top"))),
                (
                    "sectionName".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("section_name")
                            .unwrap_or_default(),
                    ),
                ),
                ("creamed".to_string(), Value::Bool(row.get("is_cream"))),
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

#[utoipa::path(
    get,
    path = "/api/bbs/subject/view/{id}",
    params(
        ("id" = String, Path, description = "Subject ID")
    ),
    responses(
        (status = 200, description = "Success", body = serde_json::Value),
        (status = 400, description = "Bad Request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal Server Error")
    ),
    tag = "bbs"
)]
pub async fn view(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            // O37-A：同上，view 读现役表并对 TIMESTAMP 显式 ::text。
            "SELECT id, title, author_id, section_id, content, reply_count, view_count, is_top, \
             create_time::text AS create_time \
             FROM x_bbs_topic \
             WHERE id = $1 AND disable = false AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    match row {
        Some(row) => {
            let data = Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "authorId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("author_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "sectionId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("section_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "content".to_string(),
                    Value::String(row.get::<_, Option<String>>("content").unwrap_or_default()),
                ),
                (
                    "replyCount".to_string(),
                    Value::Number(serde_json::Number::from(row.get::<_, i32>("reply_count"))),
                ),
                (
                    "viewCount".to_string(),
                    Value::Number(serde_json::Number::from(row.get::<_, i32>("view_count"))),
                ),
                ("isTop".to_string(), Value::Bool(row.get("is_top"))),
                (
                    "createTime".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("create_time")
                            .unwrap_or_default(),
                    ),
                ),
            ]));
            Ok(Json(ActionResult::success(data)))
        }
        None => Ok(Json(ActionResult::success(Value::Null))),
    }
}

#[utoipa::path(
    post,
    path = "/api/bbs/subject/create",
    request_body = serde_json::Value,
    responses(
        (status = 200, description = "Success", body = serde_json::Value),
        (status = 400, description = "Bad Request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal Server Error")
    ),
    tag = "bbs"
)]
pub async fn create(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Json(payload): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let sess = crate::require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let title = payload
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let section_id = payload
        .get("sectionId")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    // 安全审计 2026-10 四轮 F9：author_id 此前完全取请求体且无会话 → 任一登录用户
    // 可以任意 person 身份发帖（冒名）。改以会话身份为权威，请求体 authorId 不再被读；
    // 请求体显式写他人时仅管理员放行（门禁 spoof-write 需要 403 而非静默改写）。
    crate::reject_impersonation(&pool, &sess, &payload, &["author_id", "authorId"]).await?;
    let author_id = sess.person_unique.clone();
    let content = payload
        .get("content")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    // R302 BBS 回显缺陷：PC 默认/我的/版块筛选列表读 x_bbs_topic 现役表。
    // 这里与 assemble_control u2_subject_save 的 INSERT 字段保持一致，作者身份仍以会话为权威；
    // sectionName/subjectType/forumId 只从请求体读取展示元数据，不参与身份判定。
    let body_str = |keys: &[&str]| -> String {
        keys.iter()
            .find_map(|key| {
                payload
                    .get(*key)
                    .and_then(|value| value.as_str())
                    .map(|value| value.trim().to_string())
                    .filter(|value| !value.is_empty())
            })
            .unwrap_or_default()
    };
    let forum_id = body_str(&["forumId", "forum_id"]);
    let section_name = body_str(&["sectionName", "section_name"]);
    let subject_type = body_str(&["subjectType", "subject_type"]);

    client
        .execute(
            "INSERT INTO x_bbs_topic (id, title, content, author_id, creator, forum_id, section_id, section_name, subject_type, create_time) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, NOW())",
            &[
                &id,
                &title,
                &content,
                &author_id,
                &author_id,
                &forum_id,
                &section_id,
                &section_name,
                &subject_type,
            ],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([
            ("id".to_string(), Value::String(id)),
            ("title".to_string(), Value::String(title)),
            ("sectionId".to_string(), Value::String(section_id)),
        ]),
    ))))
}

#[utoipa::path(
    get,
    path = "/api/bbs/subject/search",
    params(
        ("keyword" = Option<String>, Query, description = "Search keyword")
    ),
    responses(
        (status = 200, description = "Success", body = serde_json::Value),
        (status = 400, description = "Bad Request"),
        (status = 401, description = "Unauthorized"),
        (status = 500, description = "Internal Server Error")
    ),
    tag = "bbs"
)]
pub async fn search(
    pool: Extension<Pool>,
    Query(params): Query<SubjectSearchQuery>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let keyword = params.keyword.unwrap_or_default();

    let pattern = format!("%{}%", shared::db::escape_like(&keyword));
    let rows = client
        .query(
            // O37-A：同上，search 读现役表并对 TIMESTAMP 显式 ::text。
            "SELECT id, title, author_id, section_id, reply_count, view_count, is_top, \
             create_time::text AS create_time \
             FROM x_bbs_topic \
             WHERE title ILIKE $1 AND disable = false AND deleted_at IS NULL \
             ORDER BY create_time DESC LIMIT 20",
            &[&pattern],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(serde_json::Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                (
                    "title".to_string(),
                    Value::String(row.get::<_, Option<String>>("title").unwrap_or_default()),
                ),
                (
                    "authorId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("author_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "sectionId".to_string(),
                    Value::String(
                        row.get::<_, Option<String>>("section_id")
                            .unwrap_or_default(),
                    ),
                ),
                (
                    "replyCount".to_string(),
                    Value::Number(serde_json::Number::from(row.get::<_, i32>("reply_count"))),
                ),
                (
                    "viewCount".to_string(),
                    Value::Number(serde_json::Number::from(row.get::<_, i32>("view_count"))),
                ),
                ("isTop".to_string(), Value::Bool(row.get("is_top"))),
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
