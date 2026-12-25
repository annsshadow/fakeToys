// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

use axum::{
    Json, Router,
    extract::{Extension, Path},
    routing::{get, post, put},
};
use deadpool_postgres::Pool;
use serde_json::Value;
use shared::error::AppError;
use shared::response::ActionResult;

pub const API_BASE: &str = "/organization_assemble_authentication";

/// 读归属谓词：`creator` 为本人 OR 调用者管理员。**写进 SQL WHERE**，不做先查后判；
/// `creator` 为 NULL 时不命中（fail-closed）。
fn creator_owner_predicate(actor_ph: &str) -> String {
    format!(
        "id = $1 AND (creator = {actor_ph} OR EXISTS(\
         SELECT 1 FROM auth_person p \
           JOIN auth_person_role pr ON pr.person_id = p.id \
           JOIN auth_role r ON r.id = pr.role_id \
          WHERE {} \
            AND r.name = 'admin' AND r.deleted_at IS NULL AND r.disable = false))",
        shared::identity::caller_id_is("p", actor_ph)
    )
}

pub mod routes;
pub mod u2;

#[cfg(test)]
mod tests_manual;

// ──────────────────────────────────────────────────────────────────────────────
// 组织架构查询（保持既有契约路径）
// ──────────────────────────────────────────────────────────────────────────────

// ──────────────────────────────────────────────────────────────────────────────
// 路由
// ──────────────────────────────────────────────────────────────────────────────

pub fn router(pool: Pool) -> Router {
    routes::router(pool)
}

pub fn organization_assemble_authentication_router() -> Router {
    Router::new()
        .route("/organization/assemble/authentication/person/{id}/icon", get(person_id_icon))
        .route("/organization/assemble/authentication/identity/{id}", get(identity_id))
        // ══ 认证域契约补齐（u2）═════
        // AuthenticationAction（类路径 authentication）
        .route(
            "/organization/assemble/authentication/authentication/mode",
            get(u2::mode),
        )
        .route("/organization/assemble/authentication/authentication/mockdeletetoget", get(u2::logout_get))
        .route(
            "/organization/assemble/authentication/authentication",
            post(auth::login).delete(auth::logout).get(auth::whoami),
        )
        .route(
            "/organization/assemble/authentication/authentication/captcha",
            post(u2::captcha_login),
        )
        .route(
            "/organization/assemble/authentication/authentication/captcha/width/{width}/height/{height}",
            get(u2::captcha_with_size_alias),
        )
        .route(
            "/organization/assemble/authentication/authentication/captchaRSAPublicKey",
            get(u2::captcha_rsa_public_key),
        )
        .route(
            "/organization/assemble/authentication/authentication/two/factory/login",
            post(auth::two_factor::two_factor_login),
        )
        .route(
            "/organization/assemble/authentication/authentication/code",
            post(auth::code),
        )
        .route(
            "/organization/assemble/authentication/authentication/code/credential/{credential}",
            get(auth::code_send),
        )
        .route(
            "/organization/assemble/authentication/authentication/safe/logout",
            get(u2::safe_logout_get),
        )
        .route(
            "/organization/assemble/authentication/authentication/check/token",
            post(auth::check_token::check_token),
        )
        .route(
            "/organization/assemble/authentication/authentication/switchuser",
            put(auth::switch_user::switch_user),
        )
        .route(
            "/organization/assemble/authentication/authentication/switchuser/mockputtopost",
            post(auth::switch_user::switch_user),
        )
        // BindAction
        .route(
            "/organization/assemble/authentication/bind/list",
            get(u2::bind_list),
        )
        .route(
            "/organization/assemble/authentication/bind/meta/{meta}",
            get(auth::bind::bind_poll).post(auth::bind::bind_confirm),
        )
        .route(
            "/organization/assemble/authentication/authentication/bind",
            get(auth::bind::bind),
        )
        // SsoAction
        .route(
            "/organization/assemble/authentication/sso/encrypt/client/{client}/key/{key}/credential/{credential}",
            get(u2::sso_encrypt_get),
        )
        .route(
            "/organization/assemble/authentication/sso",
            post(auth::sso::sso_post_login),
        )
        .route(
            "/organization/assemble/authentication/sso/encrypt",
            post(auth::sso::sso_encrypt),
        )
        .route(
            "/organization/assemble/authentication/sso/client/{client}/token/{token}",
            get(auth::sso::sso_get_login),
        )
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn person_id_icon(
    pool: Extension<Pool>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_one("SELECT icon_url FROM auth_person WHERE id = $1", &[&id])
        .await
        .map_err(|_| AppError::NotFound)?;
    let icon_url: String = row.get::<_, Option<String>>("icon_url").unwrap_or_default();
    let data = Value::Object(serde_json::Map::from_iter([
        ("iconUrl".to_string(), Value::String(icon_url)),
        ("id".to_string(), Value::String(id)),
    ]));
    Ok(Json(ActionResult::success(data)))
}

#[axum::debug_handler]
#[allow(non_snake_case)]
pub async fn identity_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    Path(id): Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    let actor = session
        .map(|Extension(s)| s)
        .ok_or(AppError::Unauthorized)?
        .person_unique;
    let client = shared::db::acquire(&pool).await?;
    let row = client
        .query_opt(
            &format!(
                "SELECT id, name, unit_id FROM x_org_identity WHERE {}",
                creator_owner_predicate("$2")
            ),
            &[&id, &actor],
        )
        .await
        .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?;
    let Some(row) = row else {
        let exists: bool = client
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM x_org_identity WHERE id = $1) AS row_exists",
                &[&id],
            )
            .await
            .map_err(|e| AppError::internal_with_source(concat!(file!(), ":", line!()), e))?
            .get("row_exists");
        return Err(if exists {
            AppError::Forbidden
        } else {
            AppError::NotFound
        });
    };
    let data = Value::Object(serde_json::Map::from_iter([
        ("id".to_string(), Value::String(row.get("id"))),
        ("name".to_string(), Value::String(row.get("name"))),
        (
            "unit_id".to_string(),
            Value::String(row.get::<_, Option<String>>("unit_id").unwrap_or_default()),
        ),
    ]));
    Ok(Json(ActionResult::success(data)))
}

#[cfg(test)]
mod tests_generated;
