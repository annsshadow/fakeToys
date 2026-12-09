// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 门户表面（portal assemble surface）：H5 只读页面端点。
//!
//! 本 crate 在 6dd4113b5「核心基础 OA 功能裁剪」中整体移除；移动端
//! pages/browse/browse 仍消费门户页面清单与详情，H5 浏览器复验实测 404。
//! 这里按裁剪前契约恢复 H5 需要的四个只读页面端点（最小面，不是整库回滚），
//! 全部带会话门，只读取未软删的 x_portal_page。
//!
//! 门户页面是发布后的共享内容，读端点不做逐行归属过滤（会话门即鉴权档），
//! 与裁剪前实现一致；写端点不在本次恢复范围。

use axum::{
    extract::{Extension, Path},
    routing::get,
    Json, Router,
};
use deadpool_postgres::Pool;
use serde_json::{Map, Value};
use shared::error::AppError;
use shared::response::ActionResult;
use shared::session::Session;

/// 会话存在档门：无会话 → 401。
fn u4_require_session(session: Option<Extension<Session>>) -> Result<Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

/// 路径段校验：trim 后非空且不超过 200 字符，任何 DB 访问之前完成。
fn u4_segment(raw: &str, name: &str) -> Result<String, AppError> {
    let value = raw.trim();
    if value.is_empty() {
        return Err(AppError::BadRequest(format!("{name} is required")));
    }
    if value.chars().count() > 200 {
        return Err(AppError::BadRequest(format!(
            "{name} must be at most 200 characters"
        )));
    }
    Ok(value.to_string())
}

fn text(row: &deadpool_postgres::tokio_postgres::Row, column: &str) -> Value {
    Value::String(row.get::<_, Option<String>>(column).unwrap_or_default())
}

fn page_json(row: &deadpool_postgres::tokio_postgres::Row, content_column: &str) -> Value {
    Value::Object(Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        ("name".to_string(), Value::String(row.get("name"))),
        ("content".to_string(), text(row, content_column)),
        ("creator".to_string(), text(row, "creator")),
        ("createTime".to_string(), text(row, "create_time")),
    ]))
}

/// 门户页面清单（移动端门户页签）。
pub async fn page_list_portal_portal(
    Extension(pool): Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(portal): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _session = u4_require_session(session)?;
    let portal = u4_segment(&portal, "portal")?;

    let client = shared::db::acquire(&pool).await?;
    let rows = client
        .query(
            "SELECT id, name, category, creator, create_time::text AS create_time \
             FROM x_portal_page WHERE portal_id = $1 AND deleted_at IS NULL \
             ORDER BY create_time DESC NULLS LAST, id LIMIT 100",
            &[&portal],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    drop(client);

    let data: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Object(Map::from_iter([
                ("id".to_string(), Value::String(row.get("id"))),
                ("name".to_string(), Value::String(row.get("name"))),
                ("category".to_string(), text(row, "category")),
                ("creator".to_string(), text(row, "creator")),
                ("createTime".to_string(), text(row, "create_time")),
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

async fn page_detail(
    pool: &Pool,
    session: Option<Extension<Session>>,
    sql: &str,
    params: &[&(dyn deadpool_postgres::tokio_postgres::types::ToSql + Sync)],
    content_column: &str,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let _session = u4_require_session(session)?;
    let client = shared::db::acquire(pool).await?;
    let row = client
        .query_opt(sql, params)
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    drop(client);
    Ok(Json(ActionResult::success(page_json(&row, content_column))))
}

/// 页面详情（移动端点击门户行）。
pub async fn page_v2_id(
    Extension(pool): Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let id = u4_segment(&id, "id")?;
    page_detail(
        &pool,
        session,
        "SELECT id, name, content, creator, create_time::text AS create_time \
         FROM x_portal_page WHERE id = $1 AND deleted_at IS NULL",
        &[&id],
        "content",
    )
    .await
}

/// 移动端页面视图（含移动布局内容）。
pub async fn page_v2_id_mobile(
    Extension(pool): Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let id = u4_segment(&id, "id")?;
    page_detail(
        &pool,
        session,
        "SELECT id, name, mobile_content, creator, create_time::text AS create_time \
         FROM x_portal_page WHERE id = $1 AND deleted_at IS NULL",
        &[&id],
        "mobile_content",
    )
    .await
}

/// 按页面 flag + 门户 flag 取详情。
pub async fn page_v2_flag_portal_portal_flag(
    Extension(pool): Extension<Pool>,
    session: Option<Extension<Session>>,
    Path((flag, portal_flag)): Path<(String, String)>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let flag = u4_segment(&flag, "flag")?;
    let portal_flag = u4_segment(&portal_flag, "portalFlag")?;
    page_detail(
        &pool,
        session,
        "SELECT id, name, content, creator, create_time::text AS create_time \
         FROM x_portal_page WHERE flag = $1 AND portal_flag = $2 AND deleted_at IS NULL LIMIT 1",
        &[&flag, &portal_flag],
        "content",
    )
    .await
}

pub fn router(pool: Pool) -> Router {
    Router::new()
        .route(
            "/portal/assemble/surface/page/list/portal/{portal}",
            get(page_list_portal_portal),
        )
        .route("/portal/assemble/surface/page/v2/{id}", get(page_v2_id))
        .route(
            "/portal/assemble/surface/page/v2/{id}/mobile",
            get(page_v2_id_mobile),
        )
        .route(
            "/portal/assemble/surface/page/v2/{flag}/portal/{portalFlag}",
            get(page_v2_flag_portal_portal_flag),
        )
        .layer(Extension(pool))
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_generated;
