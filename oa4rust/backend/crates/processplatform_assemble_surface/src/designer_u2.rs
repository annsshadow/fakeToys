// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

//! 流程设计器 U2 端点（H5 流程发起 / 桌面流程列表同源）。
//!
//! 这两个端点原先属于 `processplatform_assemble_designer`，随 6dd4113b5
//! 「核心基础 OA 功能裁剪」整体移除；移动端 pages/process/start 与桌面
//! ProcessWork 仍在调用，H5 浏览器复验实测 404。这里在已挂载的 surface crate
//! 内按裁剪前契约恢复最小只读面（不整库回滚）：
//!
//! - `GET /processplatform/assemble/designer/list/{category}`：`all` 不过滤；
//! - `GET /processplatform/assemble/designer/get/{id}`：返回流程定义 JSON。
//!
//! 两个端点都先过会话门；get 沿用裁剪前的读归属档（创建人非空 → 本人或 admin，
//! 为空 → 仅 admin，fail-closed）。列表是发起流程的共享目录，人人可见，
//! 因此只要求会话、不做逐行归属过滤。

use axum::{
    Json,
    extract::{Extension, Path, Query},
};
use deadpool_postgres::Pool;
use serde::Deserialize;
use shared::error::AppError;
use shared::response::{ActionResult, page_window};
use shared::session::Session;

use crate::dto::designer::{FlowDetail, FlowListRow};

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub page: Option<i64>,
    pub size: Option<i64>,
}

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

/// 读归属档（与裁剪前 `guard_read_creator` 同义）：
/// 创建人非空 → 本人或 admin；为空 / NULL → 仅 admin（fail-closed）。
pub(crate) async fn u4_require_process_owner(
    pool: &Pool,
    session: &Session,
    creator: Option<&str>,
) -> Result<(), AppError> {
    match creator.map(str::trim).filter(|c| !c.is_empty()) {
        Some(creator) => shared::middleware::require_owner(pool, session, creator).await,
        None => {
            if shared::middleware::is_admin(pool, &session.person_unique).await {
                Ok(())
            } else {
                Err(AppError::Forbidden)
            }
        }
    }
}

/// 流程定义清单（移动端「可发起流程」+ 桌面设计器列表）。
pub async fn designer_list_flows(
    Extension(pool): Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(category): Path<String>,
    Query(params): Query<ListQuery>,
) -> Result<Json<ActionResult<Vec<FlowListRow>>>, AppError> {
    let _session = u4_require_session(session)?;
    let category = u4_segment(&category, "category")?;
    let (size, offset) = page_window(params.page.unwrap_or(1), params.size.unwrap_or(20))?;
    let filter = if category == "all" {
        ""
    } else {
        category.as_str()
    };

    let client = shared::db::acquire(&pool).await?;
    let total: i64 = client
        .query_one(
            "SELECT COUNT(*) AS count FROM x_process_definition \
             WHERE deleted_at IS NULL AND ($1::text = '' OR category = $1)",
            &[&filter],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .get("count");
    let rows = client
        .query(
            "SELECT id, name, category, status, version, creator, create_time::text AS create_time \
             FROM x_process_definition \
             WHERE deleted_at IS NULL AND ($1::text = '' OR category = $1) \
             ORDER BY create_time DESC NULLS LAST, id LIMIT $2::bigint OFFSET $3::bigint",
            &[&filter, &size, &offset],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    drop(client);

    let data: Vec<FlowListRow> = rows.iter().map(FlowListRow::from_row).collect();
    Ok(Json(ActionResult::legacy_success(data, total, size)))
}

/// 流程定义详情（移动端发起页读取绑定表单 flag）。
pub async fn designer_get_flow(
    Extension(pool): Extension<Pool>,
    session: Option<Extension<Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<FlowDetail>>, AppError> {
    let session = u4_require_session(session)?;
    let id = u4_segment(&id, "id")?;

    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            "SELECT id, name, category, process_definition, version, creator, \
                    create_time::text AS create_time, update_time::text AS update_time \
             FROM x_process_definition WHERE id = $1 AND deleted_at IS NULL",
            &[&id],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
        .ok_or(AppError::NotFound)?;
    drop(client);

    u4_require_process_owner(
        &pool,
        &session,
        row.get::<_, Option<String>>("creator").as_deref(),
    )
    .await?;

    Ok(Json(ActionResult::success(FlowDetail::from_row(&row))))
}
