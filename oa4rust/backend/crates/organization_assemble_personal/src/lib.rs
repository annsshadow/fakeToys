// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    Json, Router,
    extract::{Extension, Path},
    routing::{get, post},
};
use deadpool_postgres::Pool;
use serde_json::Value;
use shared::{error::AppError, response::ActionResult};

pub const API_BASE: &str = "/organization_assemble_personal";
mod dto;
pub mod routes;

use crate::dto::personal_setting_row::PersonalSettingRow;
use crate::dto::user_role_row::UserRoleRow;

/// 安全审计（round4-b75）：个人自定义字段更新真写收"会话存在档"门禁。
/// 无会话（Option<Extension<Session>> = None）→ 401，门置于首个 DB 访问
/// （`pool.get()`）之前，杜绝匿名改写 `x_org_custom.field_value`。
/// 注：UPDATE 仅按 id 过滤、无属主/归属条件（IDOR 收紧残留，列 §五）。
fn require_session(
    session: Option<Extension<shared::session::Session>>,
) -> Result<shared::session::Session, AppError> {
    session.map(|Extension(s)| s).ok_or(AppError::Unauthorized)
}

#[cfg(test)]
mod security_gate_tests_b75;
#[cfg(test)]
#[allow(clippy::module_inception)]
mod tests;
#[cfg(test)]
mod tests_generated;

#[cfg(test)]
mod tests_manual;
// 安全审计（读 IDOR 批次 2）：个人设置/角色的读归属「本人 OR 管理员」。
// 归属谓词直接进 SQL 的 WHERE，先授权后取数。
pub(crate) fn person_setting_owner_predicate(actor_ph: &str) -> String {
    let caller = shared::identity::resolve_expr(actor_ph);
    format!(
        "id = $1 AND (id = {caller} OR EXISTS(\
         SELECT 1 FROM auth_person_role pr \
           JOIN auth_role r ON r.id = pr.role_id \
          WHERE pr.person_id = {caller} \
            AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false))"
    )
}

pub(crate) fn person_role_owner_predicate(actor_ph: &str) -> String {
    let caller = shared::identity::resolve_expr(actor_ph);
    format!(
        "m.person_id = $1 AND (m.person_id = {caller} OR EXISTS(\
         SELECT 1 FROM auth_person_role pr \
           JOIN auth_role r ON r.id = pr.role_id \
          WHERE pr.person_id = {caller} \
            AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false))"
    )
}

#[axum::debug_handler]
pub async fn user_setting(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let row = client
        .query_opt(
            &format!(
                "SELECT mobile, email, icon, theme, lang FROM auth_person \
                  WHERE {} LIMIT 1",
                person_setting_owner_predicate("$2")
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    let Some(row) = row else {
        // 授权已在主查询 WHERE 内；这里只决定错误码：行存在但无权读 → 403。
        let exists = client
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM auth_person WHERE id = $1) AS row_exists",
                &[&id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .get::<_, bool>("row_exists");
        return Err(if exists {
            AppError::Forbidden
        } else {
            AppError::NotFound
        });
    };

    let data = serde_json::to_value(PersonalSettingRow::from_row(&row))
        .expect("PersonalSettingRow 必须可序列化");

    Ok(Json(ActionResult::success(data)))
}

#[axum::debug_handler]
pub async fn user_role_list(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = require_session(session)?.person_unique;
    let client = shared::db::acquire(&pool).await?;

    let rows = client
        .query(
            &format!(
                "SELECT r.id, r.name FROM x_org_group_member m \
                  JOIN x_org_role r ON m.role_id = r.id \
                 WHERE {}",
                person_role_owner_predicate("$2")
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;

    if rows.is_empty() {
        // 授权已在主查询 WHERE 内；成员关系存在但无权读 → 403。
        let exists = client
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM x_org_group_member WHERE person_id = $1) AS row_exists",
                &[&id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .get::<_, bool>("row_exists");
        if exists {
            return Err(AppError::Forbidden);
        }
    }

    let roles: Vec<Value> = rows
        .iter()
        .map(|row| {
            serde_json::to_value(UserRoleRow::from_row(row)).expect("UserRoleRow 必须可序列化")
        })
        .collect();

    Ok(Json(ActionResult::success(Value::Object(
        serde_json::Map::from_iter([("roles".to_string(), Value::Array(roles))]),
    ))))
}

pub fn organization_assemble_personal_router() -> Router {
    Router::new()
        .route(
            "/organization/assemble/personal/{id}/setting",
            get(user_setting),
        )
        .route(
            "/organization/assemble/personal/{id}/role/list",
            get(user_role_list),
        )
        .route(
            "/organization/assemble/personal/custom/{id}/mockputtopost",
            post(custom_mockputtopost),
        )
}

pub async fn custom_mockputtopost(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
    Json(req): Json<Value>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    let value = req.get("fieldValue").and_then(|v| v.as_str()).unwrap_or("");
    let n = client
        .execute(
            "UPDATE x_org_custom SET field_value = $2 WHERE id = $1 AND deleted_at IS NULL",
            &[&id, &value],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    Ok(Json(ActionResult::success(serde_json::json!({
        "id": id, "updated": n
    }))))
}

pub fn router(pool: Pool) -> Router {
    routes::router(pool)
}
